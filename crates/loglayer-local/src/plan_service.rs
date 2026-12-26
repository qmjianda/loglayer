//! 查询计划提交服务：后台并行计算、版本栅栏提交、取消与结果缓存。

use crate::state::{layers_allow_cache, plan_cache_key, AppState, Session};
use loglayer_core::cancel::CancelToken;
use loglayer_core::layers::{required_time_summary_formats, LayerSpec, SearchConfig};
use loglayer_core::plan::compute_plan_with_summaries;
use loglayer_core::source::CoreError;
use loglayer_core::time_index::{build_chunk_time_summaries, TimeSummaryMap};
use std::collections::BTreeMap;
use serde_json::json;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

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
                let computed = tokio::task::spawn_blocking(move || {
                    let needed_formats = required_time_summary_formats(&layers_for_job);
                    let mut summaries: TimeSummaryMap = BTreeMap::new();
                    for format in needed_formats {
                        let existing = summary_cache_for_job
                            .lock()
                            .unwrap()
                            .get(format)
                            .cloned();
                        let blocks = match existing {
                            Some(blocks) => blocks,
                            None => {
                                let built = Arc::new(build_chunk_time_summaries(
                                    &source_for_job,
                                    format,
                                    Some(&cancel_for_job),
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
                    let summary_ref = if summaries.is_empty() {
                        None
                    } else {
                        Some(&summaries)
                    };
                    compute_plan_with_summaries(
                        &source_for_job,
                        &layers_for_job,
                        search_for_job.as_ref(),
                        Some(&cancel_for_job),
                        summary_ref,
                    )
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
        session.search_config = search;
        session.result = plan.clone();
        session.active_cancel = None;
        let visible_len = session.visible_len();
        let match_count = session.match_len();
        drop(session);
        if let Some(key) = cache_key {
            state.plan_cache.lock().unwrap().insert(key, plan);
        }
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
