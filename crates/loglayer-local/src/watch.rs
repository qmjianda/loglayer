//! 文件监视刷新：追加增量目录/计划、截断/轮转重建，所有重活都在会话锁外完成。

use crate::state::Session;
use loglayer_core::cancel::CancelToken;
use loglayer_core::json_data::{detect_json_lines, JsonLinesInfo};
use loglayer_core::layers::{LayerSpec, SearchConfig};
use loglayer_core::plan::{
    can_extend_plan_append, compute_plan, extend_plan_append, PlanResult,
};
use loglayer_core::source::{CoreError, SourceFile};
use loglayer_core::time_index::{empty_time_summary_cache, CachedTimeSummary};
use loglayer_protocol::WatchState;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::UNIX_EPOCH;

#[derive(Clone)]
pub struct WatchSnapshot {
    pub instance_id: String,
    pub generation: u64,
    pub job_seq: u64,
    pub last_size: u64,
    pub last_mtime_ns: i128,
    pub last_ctime_ns: i128,
    pub file_dev: u64,
    pub file_ino: u64,
    pub source_path: PathBuf,
    pub source: Arc<SourceFile>,
    pub layers: Vec<LayerSpec>,
    pub search_config: Option<SearchConfig>,
    pub old_result: Arc<PlanResult>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WatchMeta {
    pub size: u64,
    pub mtime_ns: i128,
    pub ctime_ns: i128,
    pub dev: u64,
    pub ino: u64,
}

pub struct WatchRefresh {
    pub source: Arc<SourceFile>,
    pub plan: Arc<PlanResult>,
    pub json_info: JsonLinesInfo,
    pub change: String,
    /// append 是否改写了旧最后一行（补全未换行末行）；为 true 时按旧口径清空时间摘要缓存。
    pub touched_last_line: bool,
}

pub fn take_snapshot(session: &Session) -> WatchSnapshot {
    WatchSnapshot {
        instance_id: session.instance_id.clone(),
        generation: session.generation,
        job_seq: session.job_seq,
        last_size: session.last_size,
        last_mtime_ns: session.last_mtime_ns,
        last_ctime_ns: session.last_ctime_ns,
        file_dev: session.file_dev,
        file_ino: session.file_ino,
        source_path: session.source_path.clone(),
        source: session.source.clone(),
        layers: session.layers().to_vec(),
        search_config: session.search_config.clone(),
        old_result: session.result.clone(),
    }
}

pub fn read_meta(path: &std::path::Path) -> std::io::Result<WatchMeta> {
    let meta = fs::metadata(path)?;
    let mtime_ns = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos() as i128)
        .unwrap_or(0);
    #[cfg(unix)]
    let (dev, ino, ctime_ns) = {
        use std::os::unix::fs::MetadataExt;
        (
            meta.dev(),
            meta.ino(),
            meta.ctime() as i128 * 1_000_000_000 + meta.ctime_nsec() as i128,
        )
    };
    #[cfg(not(unix))]
    let ctime_ns = 0i128;
    #[cfg(windows)]
    let (dev, ino) = {
        use std::os::windows::fs::MetadataExt;
        // std 尚未稳定 Windows 卷序列号/文件索引；creation_time 在新建替换时变化，作为稳定身份属性。
        (meta.creation_time(), 0)
    };
    #[cfg(not(any(unix, windows)))]
    let (dev, ino) = (0u64, 0u64);
    Ok(WatchMeta {
        size: meta.len(),
        mtime_ns,
        ctime_ns,
        dev,
        ino,
    })
}

/// 在会话锁内校验版本/任务栅栏并原子提交刷新结果；过期任务返回 false 且不修改状态。
pub fn try_commit_refresh(
    session: &mut Session,
    snapshot: &WatchSnapshot,
    refresh: WatchRefresh,
    meta: WatchMeta,
    watch_job_seq: u64,
) -> bool {
    let fence_ok = session.watch_job_seq == watch_job_seq
        && session.job_seq == snapshot.job_seq
        && session.generation == snapshot.generation
        && session.instance_id == snapshot.instance_id
        && session.last_size == snapshot.last_size
        && session.last_mtime_ns == snapshot.last_mtime_ns
        && session.last_ctime_ns == snapshot.last_ctime_ns
        && session.file_dev == snapshot.file_dev
        && session.file_ino == snapshot.file_ino;
    if !fence_ok {
        return false;
    }
    let old_generation = session.generation;
    let old_line_count = session.source.line_count();
    let WatchRefresh {
        source,
        plan,
        json_info,
        change,
        touched_last_line,
    } = refresh;
    session.source = source;
    let new_generation = session.source.generation;
    session.set_json_info(json_info);
    session.replace_result(plan);
    session.watch_state = WatchState::Ready;
    // 纯追加保留并增量扩展当前源版本的块时间摘要；旧版本/非纯追加清空相应条目。
    if change == "append" && !touched_last_line {
        let cache = session.time_summaries.clone();
        let mut guard = cache.lock().unwrap();
        let mut updated = std::collections::BTreeMap::new();
        for (format, entry) in guard.iter() {
            if entry.generation != old_generation {
                continue;
            }
            if let Ok(extended) = loglayer_core::time_index::extend_chunk_time_summaries(
                &entry.blocks,
                &session.source,
                format,
                None,
            ) {
                updated.insert(
                    format.clone(),
                    CachedTimeSummary {
                        generation: new_generation,
                        blocks: Arc::new(extended),
                    },
                );
            }
        }
        *guard = updated;
    } else {
        session.time_summaries = empty_time_summary_cache();
    }
    session.generation = session.source.generation;
    session.last_size = meta.size;
    session.last_mtime_ns = meta.mtime_ns;
    session.last_ctime_ns = meta.ctime_ns;
    session.file_dev = meta.dev;
    session.file_ino = meta.ino;
    session.verified_append_meta = None;
    session.revision += 1;
    session.sequence += 1;
    if change == "append" {
        let new_line_count = session.source.line_count();
        session.appended_total = session
            .appended_total
            .saturating_add(new_line_count.saturating_sub(old_line_count));
    } else {
        session.watch_generation += 1;
        session.appended_total = 0;
    }
    session.watch_change = change;
    session.watch_cancel = None;
    true
}

fn open_full(snapshot: &WatchSnapshot, generation: u64) -> Result<SourceFile, CoreError> {
    let requested = if snapshot.source.encoding_source == "user" {
        Some(snapshot.source.encoding.as_str())
    } else {
        None
    };
    SourceFile::open(
        &snapshot.source_path,
        &snapshot.source_path,
        false,
        requested,
        generation,
    )
}

/// 全量重开新版本并在原判定为追加时校验旧前缀未被改写；前缀不一致归类为 rewrite。
fn open_full_verified(
    snapshot: &WatchSnapshot,
    generation: u64,
    change: &mut &'static str,
) -> Result<SourceFile, CoreError> {
    let source = open_full(snapshot, generation)?;
    if *change == "append"
        && !source.prefix_matches_fingerprint(
            snapshot.source.size,
            snapshot.source.content_fingerprint(),
        )
    {
        *change = "rewrite";
    }
    Ok(source)
}

/// 计算新版本源、计划与文件元数据；不修改任何共享状态。
pub fn compute_refresh(
    snapshot: &WatchSnapshot,
    meta: WatchMeta,
    new_generation: u64,
    cancel: &CancelToken,
) -> Result<WatchRefresh, CoreError> {
    let identity_changed = meta.dev != snapshot.file_dev || meta.ino != snapshot.file_ino;
    let mut change: &'static str = if identity_changed {
        "replace"
    } else if meta.size < snapshot.last_size {
        "truncate"
    } else if meta.size == snapshot.last_size {
        "rewrite"
    } else {
        "append"
    };

    let mut incremental_used = false;
    let mut touched_last = false;
    let new_source = if change == "append" && snapshot.source.size >= 65536 {
        match SourceFile::open_incremental(
            &snapshot.source,
            Some(&snapshot.source.encoding),
            new_generation,
        ) {
            Ok((source, touched)) => {
                incremental_used = true;
                touched_last = touched;
                source
            }
            Err(CoreError::AppendConflict(_)) => {
                // 旧前缀被改写（同 inode copytruncate/原地重写且更大）：按重写全量重建，不计为新增行。
                change = "rewrite";
                open_full(snapshot, new_generation)?
            }
            Err(_) => open_full_verified(snapshot, new_generation, &mut change)?,
        }
    } else {
        // 小文件走全量重开仍必须执行与增量路径一致的前缀指纹校验，
        // 否则同 inode 截断重写为更大内容会被误判为 append（新增行数错误）。
        open_full_verified(snapshot, new_generation, &mut change)?
    };
    cancel.check()?;

    let plan = if change == "append" && incremental_used && can_extend_plan_append(&snapshot.layers)
    {
        let evaluate_from = if touched_last && snapshot.old_result.universe > 0 {
            snapshot.old_result.universe - 1
        } else {
            snapshot.old_result.universe
        };
        match extend_plan_append(
            &snapshot.old_result,
            &new_source,
            &snapshot.layers,
            snapshot.search_config.as_ref(),
            evaluate_from,
            Some(cancel),
        ) {
            Ok(plan) => plan,
            Err(CoreError::Cancelled) => return Err(CoreError::Cancelled),
            Err(_) => compute_plan(
                &new_source,
                &snapshot.layers,
                snapshot.search_config.as_ref(),
                Some(cancel),
            )?,
        }
    } else {
        compute_plan(
            &new_source,
            &snapshot.layers,
            snapshot.search_config.as_ref(),
            Some(cancel),
        )?
    };
    cancel.check()?;
    let json_info = detect_json_lines(new_source.json_sample_lines(200));
    Ok(WatchRefresh {
        source: Arc::new(new_source),
        plan: Arc::new(plan),
        json_info,
        change: change.to_string(),
        touched_last_line: touched_last,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{AppState, Session};
    use loglayer_core::layers::{parse_layers, SearchConfig};
    use loglayer_core::plan::compute_plan;
    use serde_json::json;
    use std::fs::OpenOptions;
    use std::io::Write;

    fn open_session_with_plan(
        file: &tempfile::NamedTempFile,
        layers_value: serde_json::Value,
        search: Option<SearchConfig>,
    ) -> Session {
        let state = AppState::new();
        let mut session =
            Session::open(&state, "f", file.path().to_str().unwrap(), None).unwrap();
        let layers = parse_layers(&layers_value).unwrap();
        let plan = compute_plan(&session.source, &layers, search.as_ref(), None).unwrap();
        session.install_layers(layers, "[]".into());
        session.search_config = search;
        session.replace_result(Arc::new(plan));
        session
    }

    fn open_with_plan(
        file: &tempfile::NamedTempFile,
        layers_value: serde_json::Value,
        search: Option<SearchConfig>,
    ) -> WatchSnapshot {
        take_snapshot(&open_session_with_plan(file, layers_value, search))
    }

    fn append(file: &tempfile::NamedTempFile, bytes: &[u8]) {
        let mut handle = OpenOptions::new().append(true).open(file.path()).unwrap();
        handle.write_all(bytes).unwrap();
        handle.flush().unwrap();
    }

    fn big_lines_file(ending_with_newline: bool) -> tempfile::NamedTempFile {
        let mut content = String::new();
        let mut i = 0usize;
        while content.len() < 70_000 {
            content.push_str(&format!(
                "2026-01-01 10:00:00 INFO keep needle line {i:05} payload payload\n"
            ));
            i += 1;
        }
        if !ending_with_newline {
            content.push_str("last line alpha beta");
        }
        let mut f = tempfile::NamedTempFile::new().unwrap();
        f.write_all(content.as_bytes()).unwrap();
        f.flush().unwrap();
        f
    }

    fn large_timed_lines_file(ending_with_newline: bool) -> tempfile::NamedTempFile {
        let mut content = String::new();
        let mut i = 0usize;
        while content.len() < 1_100_000 {
            content.push_str(&format!(
                "2026-01-01 10:{:02}:{:02} INFO line {i} payload payload\n",
                (i / 60) % 60,
                i % 60
            ));
            i += 1;
        }
        if !ending_with_newline {
            content.push_str("2026-01-01 10:59:59 last no newline");
        }
        let mut f = tempfile::NamedTempFile::new().unwrap();
        f.write_all(content.as_bytes()).unwrap();
        f.flush().unwrap();
        f
    }

    #[test]
    fn pure_append_extends_time_summaries_and_touched_last_line_clears() {
        use loglayer_core::time_index::build_chunk_time_summaries;

        let file = large_timed_lines_file(true);
        let mut session = open_session_with_plan(&file, json!([]), None);
        session.watch_job_seq = 7;
        let initial = build_chunk_time_summaries(&session.source, "auto", None).unwrap();
        assert!(initial.len() >= 2, "fixture must span multiple blocks: {}", initial.len());
        let initial_generation = session.generation;
        {
            let mut cache = session.time_summaries.lock().unwrap();
            cache.insert(
                "auto".into(),
                CachedTimeSummary {
                    generation: initial_generation,
                    blocks: Arc::new(initial),
                },
            );
            cache.insert(
                "iso".into(),
                CachedTimeSummary {
                    generation: initial_generation.wrapping_add(999),
                    blocks: Arc::new(Vec::new()),
                },
            );
        }
        let snapshot = take_snapshot(&session);
        append(&file, b"2026-01-01 11:00:00 INFO appended\n");
        let meta = read_meta(&file.path()).unwrap();
        let refresh = compute_refresh(&snapshot, meta, 300, &CancelToken::new()).unwrap();
        assert!(try_commit_refresh(&mut session, &snapshot, refresh, meta, 7));
        let cached = session
            .time_summaries
            .lock()
            .unwrap()
            .get("auto")
            .cloned()
            .expect("纯追加必须保留并扩展时间摘要缓存");
        assert_eq!(
            cached.generation, session.generation,
            "扩展后的摘要必须标记为新源版本"
        );
        let full = build_chunk_time_summaries(&session.source, "auto", None).unwrap();
        assert_eq!(*cached.blocks, full, "扩展后的摘要必须与全量重建一致");
        assert!(
            !session.time_summaries.lock().unwrap().contains_key("iso"),
            "非旧会话版本的摘要条目必须在纯追加刷新时丢弃"
        );

        // 补全未换行末行的追加必须清空摘要缓存（旧规范口径）
        let file2 = large_timed_lines_file(false);
        let mut session2 = open_session_with_plan(&file2, json!([]), None);
        session2.watch_job_seq = 7;
        let init2 = build_chunk_time_summaries(&session2.source, "auto", None).unwrap();
        session2.time_summaries.lock().unwrap().insert(
            "auto".into(),
            CachedTimeSummary {
                generation: session2.generation,
                blocks: Arc::new(init2),
            },
        );
        let snap2 = take_snapshot(&session2);
        append(&file2, b" extended 2026-01-01 12:00:00\n");
        let meta2 = read_meta(&file2.path()).unwrap();
        let refresh2 = compute_refresh(&snap2, meta2, 301, &CancelToken::new()).unwrap();
        assert!(try_commit_refresh(&mut session2, &snap2, refresh2, meta2, 7));
        assert!(
            session2.time_summaries.lock().unwrap().is_empty(),
            "touched_last_line 追加必须清空时间摘要缓存"
        );
    }

    #[test]
    fn incremental_append_refresh_matches_full_recompute() {
        let file = big_lines_file(true);
        let layers_value = json!([
            {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"keep","regex":false}}
        ]);
        let search = Some(SearchConfig {
            query: "needle".into(),
            regex: false,
            case_sensitive: false,
            whole_word: false,
            mode: "highlight".into(),
            include_hidden: false,
        });
        let snapshot = open_with_plan(&file, layers_value, search.clone());
        let old_lines = snapshot.source.line_count();
        append(&file, b"2026-01-01 10:00:01 INFO keep needle appended\nplain line\n");
        let meta = read_meta(&file.path()).unwrap();
        let refresh = compute_refresh(&snapshot, meta, 100, &CancelToken::new()).unwrap();
        assert_eq!(refresh.change, "append");
        assert_eq!(refresh.source.line_count(), old_lines + 2);
        let full = compute_plan(&refresh.source, &snapshot.layers, search.as_ref(), None).unwrap();
        assert_eq!(refresh.plan.visible_len, full.visible_len);
        assert_eq!(refresh.plan.matches.to_vec(), full.matches.to_vec());
        assert_eq!(
            refresh.plan.visible.as_ref().map(|v| v.to_vec()),
            full.visible.as_ref().map(|v| v.to_vec())
        );
    }

    #[test]
    fn append_touching_last_line_matches_full_recompute() {
        let file = big_lines_file(false);
        let layers_value = json!([
            {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"alpha","regex":false}}
        ]);
        let snapshot = open_with_plan(&file, layers_value, None);
        let old_lines = snapshot.source.line_count();
        append(&file, b" extended\nalpha new line\n");
        let meta = read_meta(&file.path()).unwrap();
        let refresh = compute_refresh(&snapshot, meta, 101, &CancelToken::new()).unwrap();
        assert_eq!(refresh.change, "append");
        assert_eq!(refresh.source.line_count(), old_lines + 1);
        let full = compute_plan(&refresh.source, &snapshot.layers, None, None).unwrap();
        assert_eq!(
            refresh.plan.visible.as_ref().map(|v| v.to_vec()),
            full.visible.as_ref().map(|v| v.to_vec())
        );
        // 旧最后一行被改写后重新匹配
        assert!(refresh.plan.visible.as_ref().unwrap().contains(old_lines - 1));
    }

    // Windows 上已映射文件不能被截断/改写（ERROR_USER_MAPPED_FILE），该用例仅 Unix 验证原地重写/截断/替换。
    #[cfg(unix)]
    #[test]
    fn rewrite_truncate_and_replace_detect_changes() {
        let file = big_lines_file(true);
        let snapshot = open_with_plan(&file, json!([]), None);
        let old_count = snapshot.source.line_count();

        // 同大小改写
        std::fs::write(file.path(), vec![b'x'; snapshot.last_size as usize]).unwrap();
        let meta = read_meta(&file.path()).unwrap();
        let rewrite = compute_refresh(&snapshot, meta, 102, &CancelToken::new()).unwrap();
        assert_eq!(rewrite.change, "rewrite");
        assert_eq!(rewrite.source.line_count(), 1);

        // 截断（同一 inode，更小）
        std::fs::write(file.path(), b"one\ntwo\n").unwrap();
        let meta = read_meta(&file.path()).unwrap();
        let truncated = compute_refresh(&snapshot, meta, 103, &CancelToken::new()).unwrap();
        assert_eq!(truncated.change, "truncate");
        assert_eq!(truncated.source.line_count(), 2);
        assert!(truncated.source.line_count() < old_count);

        // 轮转替换（inode 变化）
        std::fs::write(file.path(), b"replacement\n").unwrap();
        let meta = WatchMeta {
            size: 12,
            mtime_ns: 1,
            ctime_ns: 1,
            dev: snapshot.file_dev.wrapping_add(1),
            ino: snapshot.file_ino.wrapping_add(1),
        };
        let replaced = compute_refresh(&snapshot, meta, 104, &CancelToken::new()).unwrap();
        assert_eq!(replaced.change, "replace");
        assert_eq!(replaced.source.size, 12);
    }

    // 同 inode 前缀被改写且新文件更大（copytruncate / 原地重写）：不得把新字节接到旧索引上。
    #[cfg(unix)]
    #[test]
    fn larger_same_inode_rewrite_rebuilds_instead_of_appending_stale_index() {
        let file = big_lines_file(true);
        let snapshot = open_with_plan(&file, json!([]), None);
        let old_size = snapshot.last_size;
        let mut replacement = String::new();
        while replacement.len() <= old_size as usize + 4096 {
            replacement.push_str("REPLACED copytruncate new content\n");
        }
        std::fs::write(file.path(), &replacement).unwrap();
        let meta = read_meta(&file.path()).unwrap();
        assert!(meta.size > old_size);
        let refresh = compute_refresh(&snapshot, meta, 120, &CancelToken::new()).unwrap();
        assert_eq!(
            refresh.change, "rewrite",
            "前缀被改写的更大同 inode 文件不得按追加处理"
        );
        let full_source = SourceFile::open(file.path(), file.path(), false, None, 121).unwrap();
        assert_eq!(refresh.source.line_count(), full_source.line_count());
        assert_eq!(
            refresh.source.read_physical_trimmed(0).as_deref(),
            Some("REPLACED copytruncate new content")
        );
        let full_plan =
            compute_plan(&refresh.source, &snapshot.layers, snapshot.search_config.as_ref(), None)
                .unwrap();
        assert_eq!(refresh.plan.visible_len, full_plan.visible_len);
        assert_eq!(refresh.plan.matches.to_vec(), full_plan.matches.to_vec());
    }

    // 小文件（<64KiB 增量阈值）同样必须走前缀指纹校验，不得把同 inode 重写误判为追加。
    #[cfg(unix)]
    #[test]
    fn small_file_larger_inplace_rewrite_is_rewrite_not_append() {
        let mut file = tempfile::NamedTempFile::new().unwrap();
        file.write_all(b"alpha\n").unwrap();
        file.flush().unwrap();
        assert!(file.path().metadata().unwrap().len() < 65536);
        let mut session = open_session_with_plan(&file, json!([]), None);
        session.watch_job_seq = 3;
        session.appended_total = 5;
        let snapshot = take_snapshot(&session);
        let old_size = snapshot.last_size;

        // 同 inode 截断后改写为更大的不同内容：前缀已变化，必须按 rewrite 全量重建。
        std::fs::write(
            file.path(),
            b"gamma\ndelta\nepsilon\nzeta\neta\ntheta\n",
        )
        .unwrap();
        let meta = read_meta(file.path()).unwrap();
        assert!(meta.size > old_size && meta.size < 65536);
        let refresh = compute_refresh(&snapshot, meta, 321, &CancelToken::new()).unwrap();
        assert_eq!(
            refresh.change, "rewrite",
            "小文件同 inode 更大内容重写必须报告 rewrite 而不是 append"
        );
        assert_eq!(refresh.source.line_count(), 6);
        assert!(try_commit_refresh(&mut session, &snapshot, refresh, meta, 3));
        assert_eq!(session.appended_total, 0);
        assert_eq!(session.watch_change, "rewrite");

        // 同一小文件随后仅尾部追加：前缀未变，必须继续保持 append 语义。
        let snapshot2 = take_snapshot(&session);
        append(&file, b"iota\n");
        let meta2 = read_meta(file.path()).unwrap();
        let refresh2 = compute_refresh(&snapshot2, meta2, 322, &CancelToken::new()).unwrap();
        assert_eq!(refresh2.change, "append");
        assert_eq!(refresh2.source.line_count(), 7);
        assert!(try_commit_refresh(&mut session, &snapshot2, refresh2, meta2, 3));
        assert_eq!(session.appended_total, 1);
        assert_eq!(session.watch_change, "append");
    }

    #[test]
    fn commit_fence_accepts_current_task_and_rejects_late_task() {
        let file = big_lines_file(true);
        let mut session = open_session_with_plan(&file, json!([]), None);
        session.watch_job_seq = 7;
        let snapshot = take_snapshot(&session);
        let old_revision = session.revision;
        append(&file, b"fresh line\n");
        let meta = read_meta(&file.path()).unwrap();
        let refresh =
            compute_refresh(&snapshot, meta, 200, &CancelToken::new()).unwrap();
        assert!(try_commit_refresh(
            &mut session,
            &snapshot,
            refresh,
            meta,
            7
        ));
        assert_eq!(session.revision, old_revision + 1);
        assert_eq!(session.appended_total, 1);
        assert_eq!(session.generation, 200);

        // 另一耗时旧任务基于更新前的快照迟到完成：必须被拒绝且不污染当前版本
        let current_generation = session.generation;
        let current_lines = session.source.line_count();
        append(&file, b"another line\n");
        let meta2 = read_meta(&file.path()).unwrap();
        let stale_refresh =
            compute_refresh(&snapshot, meta2, 201, &CancelToken::new()).unwrap();
        assert!(!try_commit_refresh(
            &mut session,
            &snapshot,
            stale_refresh,
            meta2,
            7
        ));
        assert_eq!(session.generation, current_generation);
        assert_eq!(session.source.line_count(), current_lines);
        assert_eq!(session.revision, old_revision + 1);
    }

    #[test]
    fn cancelled_refresh_does_not_build_result() {
        let file = big_lines_file(true);
        let snapshot = open_with_plan(&file, json!([]), None);
        let meta = read_meta(&file.path()).unwrap();
        let token = CancelToken::new();
        token.cancel();
        let err = compute_refresh(&snapshot, meta, 105, &token).err().unwrap();
        assert!(matches!(err, CoreError::Cancelled));
    }

    #[test]
    fn read_meta_reports_platform_file_identity() {
        let mut file = tempfile::NamedTempFile::new().unwrap();
        file.write_all(b"identity\n").unwrap();
        file.flush().unwrap();
        let meta = read_meta(file.path()).unwrap();
        assert!(
            meta.dev != 0 || meta.ino != 0,
            "file identity must be available on this platform (dev={}, ino={})",
            meta.dev,
            meta.ino
        );
    }

    #[test]
    fn watch_refresh_rebuilds_render_plan_when_json_lines_detection_changes() {
        let mut file = tempfile::NamedTempFile::new().unwrap();
        file.write_all(b"plain line\n").unwrap();
        file.flush().unwrap();
        let mut session = open_session_with_plan(&file, json!([]), None);
        let before = session.render_plan().clone();
        assert!(session.read_display_rows(0, 1)[0]
            .as_ref()
            .map(|row| matches!(row, loglayer_protocol::DisplayRow::Line { segments, .. } if segments.is_empty()))
            .unwrap_or(false));
        // 重写文件为 JSON 行并走 watch 提交路径，json_info.is_json_lines 变为 true。
        std::fs::write(file.path(), "{\"level\":\"ERROR\",\"n\":1}\n").unwrap();
        let snapshot = take_snapshot(&session);
        let meta = read_meta(&file.path()).unwrap();
        let refresh = compute_refresh(&snapshot, meta, 900, &CancelToken::new()).unwrap();
        assert!(refresh.json_info.is_json_lines, "重写后的 JSON 行应被检测为 json_lines");
        assert!(try_commit_refresh(&mut session, &snapshot, refresh, meta, 0));
        assert!(!Arc::ptr_eq(&before, session.render_plan()));
        let rows = session.read_display_rows(0, 1);
        let Some(loglayer_protocol::DisplayRow::Line { segments, .. }) = rows[0].as_ref() else { panic!("line row") };
        assert!(!segments.is_empty(), "watch 刷新后自动 JSON 结构化计划必须重建并生效");
    }
}
