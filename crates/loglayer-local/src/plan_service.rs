//! 查询计划提交服务：后台并行计算、版本栅栏提交、取消与结果缓存。

use crate::state::{layers_allow_cache, plan_cache_key, AppState, Session};
use loglayer_core::cancel::CancelToken;
use loglayer_core::layers::{required_time_summary_formats, LayerSpec, SearchConfig};
use loglayer_core::plan::compute_plan_with_summaries_and_progress;
use loglayer_core::source::CoreError;
use loglayer_core::time_index::{
    build_chunk_time_summaries_with_progress, TimeSummaryMap,
};
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;

struct ProgressEmitter {
    tx: broadcast::Sender<String>,
    file_id: String,
    op: &'static str,
    last_percent: AtomicU64,
}

impl ProgressEmitter {
    fn new(tx: broadcast::Sender<String>, file_id: String, op: &'static str) -> Arc<Self> {
        Arc::new(Self {
            tx,
            file_id,
            op,
            last_percent: AtomicU64::new(0),
        })
    }

    fn started(&self) {
        let message = json!({
            "signal": "operationStarted",
            "args": [json!(self.file_id), json!(self.op)],
        })
        .to_string();
        let _ = self.tx.send(message);
    }

    fn emit_fraction(&self, fraction: f32) {
        let pct = (fraction.clamp(0.0, 1.0) * 100.0).round() as u64;
        self.emit_percent(pct);
    }

    fn emit_percent(&self, pct: u64) {
        let pct = pct.min(100);
        loop {
            let previous = self.last_percent.load(Ordering::Relaxed);
            if pct <= previous {
                return;
            }
            if pct < 100 && pct.saturating_sub(previous) < 5 {
                return;
            }
            if self
                .last_percent
                .compare_exchange(previous, pct, Ordering::SeqCst, Ordering::Relaxed)
                .is_ok()
            {
                let message = json!({
                    "signal": "operationProgress",
                    "args": [json!(self.file_id), json!(self.op), json!(pct)],
                })
                .to_string();
                let _ = self.tx.send(message);
                return;
            }
        }
    }
}

/// 提交计划结果：旧任务被取消，计算在阻塞线程池完成；只有仍属于当前请求与源版本的结果才可见。
pub async fn apply_plan_request(
    state: &Arc<AppState>,
    file_id: &str,
    layers: Vec<LayerSpec>,
    layers_json: String,
    search: Option<SearchConfig>,
    search_cache_key: String,
) -> Result<bool, CoreError> {
    let Some(session_arc) = state.get_session(file_id) else {
        return Ok(false);
    };
    let op = if search
        .as_ref()
        .map(|cfg| !cfg.query.is_empty())
        .unwrap_or(false)
    {
        "searching"
    } else {
        "filtering"
    };
    let emitter = ProgressEmitter::new(state.tx.clone(), file_id.to_string(), op);
    emitter.started();

    let (job_seq, cancel) = {
        let mut session = session_arc.lock().unwrap();
        session.job_seq += 1;
        let job_seq = session.job_seq;
        let token = CancelToken::new();
        if let Some(previous) = session.active_cancel.replace(token.clone()) {
            previous.cancel();
        }
        (job_seq, token)
    };

    loop {
        if cancel.is_cancelled() {
            return Ok(false);
        }
        let (source, generation, summary_cache) = {
            let session = session_arc.lock().unwrap();
            if session.job_seq != job_seq {
                return Ok(false);
            }
            (
                session.source.clone(),
                session.generation,
                session.time_summaries.clone(),
            )
        };
        let cache_key = if layers_allow_cache(&layers) {
            Some(plan_cache_key(&source, &layers_json, &search_cache_key))
        } else {
            None
        };
        let cached = cache_key
            .as_deref()
            .and_then(|key| state.plan_cache.lock().unwrap().get(key));
        let (plan, computed_here) = match cached {
            Some(plan) => (plan, false),
            None => {
                let source_for_job = source.clone();
                let layers_for_job = layers.clone();
                let search_for_job = search.clone();
                let cancel_for_job = cancel.clone();
                let summary_cache_for_job = summary_cache.clone();
                let emitter_for_job = emitter.clone();
                let computed = tokio::task::spawn_blocking(move || {
                    let needed_formats = required_time_summary_formats(&layers_for_job);
                    let total_formats = needed_formats.len().max(1) as f32;
                    let mut summaries: TimeSummaryMap = BTreeMap::new();
                    for (index, format) in needed_formats.into_iter().enumerate() {
                        let existing = summary_cache_for_job
                            .lock()
                            .unwrap()
                            .get(format)
                            .cloned();
                        let blocks = match existing {
                            Some(blocks) => blocks,
                            None => {
                                let base_fraction = (index as f32 / total_formats) * 0.35;
                                let span = 0.35 / total_formats;
                                let progress_emitter = emitter_for_job.clone();
                                let callback = move |fraction: f32| {
                                    progress_emitter.emit_fraction(
                                        base_fraction + fraction.clamp(0.0, 1.0) * span,
                                    );
                                };
                                let built = Arc::new(build_chunk_time_summaries_with_progress(
                                    &source_for_job,
                                    format,
                                    Some(&cancel_for_job),
                                    Some(&callback),
                                )?);
                                summary_cache_for_job
                                    .lock()
                                    .unwrap()
                                    .insert(format.to_string(), built.clone());
                                built
                            }
                        };
                        summaries.insert(format.to_string(), blocks);
                    }
                    emitter_for_job.emit_fraction(0.35);
                    let plan_emitter = emitter_for_job.clone();
                    let callback = move |fraction: f32| {
                        plan_emitter.emit_fraction(0.35 + fraction.clamp(0.0, 1.0) * 0.65);
                    };
                    let summary_ref = if summaries.is_empty() {
                        None
                    } else {
                        Some(&summaries)
                    };
                    let result = compute_plan_with_summaries_and_progress(
                        &source_for_job,
                        &layers_for_job,
                        search_for_job.as_ref(),
                        Some(&cancel_for_job),
                        summary_ref,
                        Some(&callback),
                    )?;
                    emitter_for_job.emit_fraction(1.0);
                    Ok::<_, CoreError>(result)
                })
                .await
                .map_err(|e| CoreError::InvalidData(format!("plan job failed: {e}")))?;
                match computed {
                    Ok(plan) => (Arc::new(plan), true),
                    Err(CoreError::Cancelled) => return Ok(false),
                    Err(err) => return Err(err),
                }
            }
        };
        if computed_here {
            state.computed_count.fetch_add(1, Ordering::Relaxed);
        }

        // 锁顺序固定为 sessions 表 -> 单个会话；提交与事件发布期间防止关闭/替换竞态。
        let sessions_guard = state.sessions.lock().unwrap();
        let current = sessions_guard
            .get(file_id)
            .map(|current| Arc::ptr_eq(current, &session_arc))
            .unwrap_or(false);
        if !current {
            return Ok(false);
        }
        let mut session = session_arc.lock().unwrap();
        if session.job_seq != job_seq {
            return Ok(false);
        }
        if session.generation != generation || session.source.generation != source.generation {
            // 文件版本已更新（如 watch 追加）：在新版本上重试，不提交旧版本结果。
            drop(session);
            drop(sessions_guard);
            if cancel.is_cancelled() {
                return Ok(false);
            }
            continue;
        }
        session.layers = layers;
        session.layers_json = layers_json;
        session.render_layers = crate::state::parse_render_layers_from_json(&session.layers_json);
        session.search_config = search;
        session.result = plan.clone();
        session.active_cancel = None;
        let visible_len = session.visible_len();
        let match_count = session.match_len();
        drop(session);
        if let Some(key) = cache_key {
            state.plan_cache.lock().unwrap().insert(key, plan);
        }
        emitter.emit_percent(100);
        emit_counts(state, file_id, visible_len, match_count);
        drop(sessions_guard);
        return Ok(true);
    }
}

pub fn emit_counts(state: &AppState, file_id: &str, visible_len: u64, match_count: usize) {
    state.emit(
        "pipelineFinished",
        vec![json!(file_id), json!(visible_len), json!(match_count)],
    );
    state.emit(
        "operationStatusChanged",
        vec![json!(file_id), json!("ready"), json!(100)],
    );
}

/// 取消并移除会话引用（关闭文件）；与在途任务互斥清理。
pub fn take_session(
    state: &AppState,
    file_id: &str,
) -> Option<Arc<Mutex<Session>>> {
    let removed = state.sessions.lock().unwrap().remove(file_id);
    if let Some(arc) = &removed {
        let mut session = arc.lock().unwrap();
        session.job_seq += 1;
        if let Some(token) = session.active_cancel.take() {
            token.cancel();
        }
        session.watch_job_seq += 1;
        if let Some(token) = session.watch_cancel.take() {
            token.cancel();
        }
    }
    removed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Session;
    use loglayer_core::layers::parse_layers;
    use serde_json::json;
    use std::io::Write;
    use std::sync::Mutex as StdMutex;

    fn temp_log(content: &str) -> tempfile::NamedTempFile {
        let mut f = tempfile::NamedTempFile::new().unwrap();
        f.write_all(content.as_bytes()).unwrap();
        f.flush().unwrap();
        f
    }

    async fn open_session(
        state: &Arc<AppState>,
        file_id: &str,
        file: &tempfile::NamedTempFile,
    ) -> Arc<StdMutex<Session>> {
        let session = Session::open(state, file_id, file.path().to_str().unwrap(), None).unwrap();
        let arc = Arc::new(StdMutex::new(session));
        state
            .sessions
            .lock()
            .unwrap()
            .insert(file_id.to_string(), arc.clone());
        arc
    }

    fn layers_of(value: serde_json::Value) -> (Vec<LayerSpec>, String) {
        let json = value.to_string();
        (parse_layers(&value).unwrap(), json)
    }

    #[tokio::test]
    async fn invalid_sync_keeps_previous_plan_and_layers() {
        let state = Arc::new(AppState::new());
        let file = temp_log("alpha\nbeta\ngamma\n");
        let session = open_session(&state, "f", &file).await;
        let (layers, layers_json) = layers_of(json!([
            {"id":"good","type":"FILTER","name":"f","enabled":true,"config":{"query":"beta","regex":false}}
        ]));
        let ok = apply_plan_request(
            &state,
            "f",
            layers,
            layers_json,
            None,
            "null".into(),
        )
        .await
        .unwrap();
        assert!(ok);
        {
            let guard = session.lock().unwrap();
            assert_eq!(guard.visible_len(), 1);
            assert_eq!(guard.layers[0].id, "good");
        }

        let (bad_layers, bad_json) = layers_of(json!([
            {"id":"bad","type":"FILTER","name":"bad","enabled":true,"config":{"query":"(","regex":true}}
        ]));
        let result = apply_plan_request(
            &state,
            "f",
            bad_layers,
            bad_json,
            None,
            "null".into(),
        )
        .await;
        assert!(result.is_err());
        let guard = session.lock().unwrap();
        assert_eq!(guard.layers.len(), 1);
        assert_eq!(guard.layers[0].id, "good");
        assert_eq!(guard.visible_len(), 1);
        assert_eq!(guard.result.matches.count(), 0);
    }

    #[tokio::test]
    async fn plan_cache_hits_and_generation_change_misses() {
        let state = Arc::new(AppState::new());
        let file = temp_log("alpha\nbeta\nalpha\n");
        let session = open_session(&state, "f", &file).await;
        let (layers, layers_json) = layers_of(json!([
            {"id":"a","type":"FILTER","name":"f","enabled":true,"config":{"query":"alpha"}}
        ]));
        assert!(apply_plan_request(
            &state,
            "f",
            layers.clone(),
            layers_json.clone(),
            None,
            "null".into(),
        )
        .await
        .unwrap());
        assert_eq!(state.computed_count.load(Ordering::Relaxed), 1);
        assert!(apply_plan_request(
            &state,
            "f",
            layers.clone(),
            layers_json.clone(),
            None,
            "null".into(),
        )
        .await
        .unwrap());
        assert_eq!(state.computed_count.load(Ordering::Relaxed), 1);
        assert_eq!(state.plan_cache.lock().unwrap().stats().hits, 1);

        // 模拟新源版本：generation/内容变化后缓存键失效，必须重算
        let new_gen = state.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let new_source =
            loglayer_core::source::SourceFile::open(file.path(), file.path(), false, None, new_gen)
                .unwrap();
        {
            let mut guard = session.lock().unwrap();
            guard.source = Arc::new(new_source);
            guard.generation = new_gen;
            guard.result = Arc::new(loglayer_core::plan::PlanResult::all_visible(3));
        }
        assert!(apply_plan_request(
            &state,
            "f",
            layers,
            layers_json,
            None,
            "null".into(),
        )
        .await
        .unwrap());
        assert_eq!(state.computed_count.load(Ordering::Relaxed), 2);
        assert_eq!(state.plan_cache.lock().unwrap().stats().misses, 2);
    }

    #[tokio::test]
    async fn time_range_queries_reuse_block_summaries() {
        let state = Arc::new(AppState::new());
        let mut content = String::from("2024-01-15 10:00:00 INFO a\n");
        content.push_str("2024-01-15 10:05:00 ERROR b\n");
        content.push_str("2024-01-15 10:10:00 INFO c\n");
        let file = temp_log(&content);
        let session = open_session(&state, "f", &file).await;
        let first_layers = json!([{
            "id":"t","type":"TIME_RANGE_FILTER","name":"time","enabled":true,
            "config":{"start_time":"2024-01-15 10:02:00","end_time":"2024-01-15 10:06:00","time_format":"auto","exclude_outside_range":true}
        }]);
        let (layers, layers_json) = layers_of(first_layers);
        assert!(apply_plan_request(
            &state,
            "f",
            layers,
            layers_json,
            None,
            "null".into(),
        )
        .await
        .unwrap());
        assert_eq!(session.lock().unwrap().visible_len(), 1);
        assert!(session
            .lock()
            .unwrap()
            .time_summaries
            .lock()
            .unwrap()
            .contains_key("auto"));

        let second_layers = json!([{
            "id":"t","type":"TIME_RANGE_FILTER","name":"time","enabled":true,
            "config":{"start_time":"2024-01-15 10:09:00","end_time":"","time_format":"auto","exclude_outside_range":true}
        }]);
        let (layers2, layers_json2) = layers_of(second_layers);
        assert!(apply_plan_request(
            &state,
            "f",
            layers2,
            layers_json2,
            None,
            "null".into(),
        )
        .await
        .unwrap());
        assert_eq!(session.lock().unwrap().visible_len(), 1);
        assert!(session
            .lock()
            .unwrap()
            .time_summaries
            .lock()
            .unwrap()
            .contains_key("auto"));
    }

    #[tokio::test]
    async fn progress_events_are_emitted_for_processing_and_cache_hits() {
        let state = Arc::new(AppState::new());
        let mut content = String::new();
        for i in 0..6000 {
            content.push_str(&format!("line {i} ERROR payload\n"));
        }
        let file = temp_log(&content);
        let _session = open_session(&state, "f", &file).await;
        let (layers, layers_json) = layers_of(json!([
            {"id":"a","type":"FILTER","name":"f","enabled":true,"config":{"query":"ERROR"}}
        ]));
        let mut rx = state.tx.subscribe();
        assert!(apply_plan_request(
            &state,
            "f",
            layers.clone(),
            layers_json.clone(),
            None,
            "null".into(),
        )
        .await
        .unwrap());
        // 第二次命中缓存也应产生 started + 100 进度事件
        assert!(apply_plan_request(
            &state,
            "f",
            layers,
            layers_json,
            None,
            "null".into(),
        )
        .await
        .unwrap());
        let mut signals = Vec::new();
        while let Ok(message) = rx.try_recv() {
            let value: serde_json::Value = serde_json::from_str(&message).unwrap();
            signals.push(value);
        }
        let started = signals
            .iter()
            .filter(|msg| msg["signal"] == "operationStarted")
            .count();
        let progress_100 = signals
            .iter()
            .filter(|msg| {
                msg["signal"] == "operationProgress"
                    && msg["args"].as_array().map(|a| a[2] == 100).unwrap_or(false)
            })
            .count();
        assert!(started >= 2);
        assert!(progress_100 >= 2);
        assert!(signals.iter().any(|msg| msg["signal"] == "pipelineFinished"));
    }

    #[tokio::test]
    async fn concurrent_requests_commit_consistent_latest_plan() {
        let state = Arc::new(AppState::new());
        let mut content = String::new();
        for i in 0..4000 {
            let group = ["alpha", "beta", "gamma", "delta"][i / 1000];
            content.push_str(&format!("{group} line {i}\n"));
        }
        let file = temp_log(&content);
        let session = open_session(&state, "f", &file).await;
        let bases = ["alpha", "beta", "gamma", "delta"];
        let mut requests = Vec::new();
        for i in 0..8 {
            let (layers, layers_json) = layers_of(json!([
                {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":bases[i % 4]}}
            ]));
            requests.push((layers, layers_json, bases[i % 4].to_string()));
        }
        let handles: Vec<_> = requests
            .into_iter()
            .map(|(layers, layers_json, query)| {
                let state = state.clone();
                async move {
                    let ok = apply_plan_request(
                        &state,
                        "f",
                        layers,
                        layers_json,
                        None,
                        "null".into(),
                    )
                    .await
                    .unwrap();
                    (ok, query)
                }
            })
            .collect();
        let results = tokio::time::timeout(
            std::time::Duration::from_secs(20),
            futures_util::future::join_all(handles),
        )
        .await
        .expect("concurrent requests timed out");
        assert!(!results.is_empty());
        assert!(results.iter().any(|(ok, _)| *ok));
        let guard = session.lock().unwrap();
        let committed_query = guard.layers[0]
            .config
            .get("query")
            .and_then(serde_json::Value::as_str)
            .unwrap()
            .to_string();
        let expected_range = match committed_query.as_str() {
            "alpha" => (0, 999),
            "beta" => (1000, 1999),
            "gamma" => (2000, 2999),
            "delta" => (3000, 3999),
            other => panic!("unexpected query {other}"),
        };
        assert_eq!(guard.visible_len(), 1000);
        let visible = guard.result.visible.as_ref().unwrap();
        assert_eq!(visible.len(), 1000);
        assert_eq!(visible.select(0), Some(expected_range.0));
        assert_eq!(visible.select(999), Some(expected_range.1));
        drop(guard);
        let source_handle = session.lock().unwrap().source.clone();
        assert!(
            Arc::strong_count(&source_handle) <= 2,
            "in-flight jobs should release source refs"
        );
    }

    #[tokio::test]
    async fn closed_file_rejects_late_plan_commit() {
        let state = Arc::new(AppState::new());
        let file = temp_log("alpha\nbeta\n");
        let _session = open_session(&state, "f", &file).await;
        take_session(&state, "f");
        let (layers, layers_json) = layers_of(json!([
            {"id":"a","type":"FILTER","name":"f","enabled":true,"config":{"query":"alpha"}}
        ]));
        let ok = apply_plan_request(
            &state,
            "f",
            layers,
            layers_json,
            None,
            "null".into(),
        )
        .await
        .unwrap();
        assert!(!ok);
        assert!(state.sessions.lock().unwrap().get("f").is_none());
    }
}
