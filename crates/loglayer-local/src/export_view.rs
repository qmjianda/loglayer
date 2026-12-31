//! 导出视图快照：在会话锁内取不可变源/结果/图层快照，随后锁外流式读取窗口。

use crate::state::{format_view_line_with_plan, Session, RENDER_LINE_MAX_BYTES};
use crate::watch::{read_meta, WatchMeta};
use loglayer_core::bitmap::LineBitmap;
use loglayer_core::export::{
    write_export as core_write_export, ExportOptions, ExportSummary,
};
use loglayer_core::layers::{LayerSpec, TransformPlan};
use loglayer_core::source::{file_content_fingerprint, SourceFile};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// 规范错误标识：源文件在导出前后发生变化时不得输出混合内容。
pub const FILE_VIEW_UNAVAILABLE: &str = "file_view_unavailable";

#[derive(Debug)]
pub enum ExportError {
    /// 磁盘视图与当前会话快照不一致，或导出过程中源发生变化。
    SourceUnavailable,
    Io(std::io::Error),
}

fn same_watch_meta(a: &WatchMeta, b: &WatchMeta) -> bool {
    a.size == b.size
        && a.mtime_ns == b.mtime_ns
        && a.ctime_ns == b.ctime_ns
        && a.dev == b.dev
        && a.ino == b.ino
}

/// 导出源基线：打开源快照时的内容采样指纹 + 导出开始时磁盘元数据。
/// 导出前后均校验，外部替换/原地改写/截断会被拒绝，避免输出陈旧或新旧混合内容。
#[derive(Clone, Debug)]
pub struct ExportSourceBaseline {
    path: PathBuf,
    meta: WatchMeta,
    fingerprint: String,
}

impl ExportSourceBaseline {
    fn capture(path: &Path, expected_fingerprint: &str) -> Result<Self, ()> {
        let before = read_meta(path).map_err(|_| ())?;
        let fingerprint = file_content_fingerprint(path).map_err(|_| ())?;
        let after = read_meta(path).map_err(|_| ())?;
        if !same_watch_meta(&before, &after) || fingerprint != expected_fingerprint {
            return Err(());
        }
        Ok(Self {
            path: path.to_path_buf(),
            meta: after,
            fingerprint,
        })
    }

    pub fn validate(&self) -> bool {
        let Ok(meta) = read_meta(&self.path) else {
            return false;
        };
        if !same_watch_meta(&meta, &self.meta) {
            return false;
        }
        file_content_fingerprint(&self.path)
            .map(|fingerprint| fingerprint == self.fingerprint)
            .unwrap_or(false)
    }
}

pub struct ExportSnapshot {
    pub source: Arc<SourceFile>,
    pub visible: Option<Arc<LineBitmap>>,
    #[allow(dead_code)]
    pub layers: Vec<LayerSpec>,
    /// 快照时预编译变换计划：导出窗口逐行复用，不受会话后续图层修改影响。
    pub transform_plan: Arc<TransformPlan>,
    pub visible_len: u64,
    pub source_path: PathBuf,
    source_baseline: ExportSourceBaseline,
}

impl Session {
    pub fn export_snapshot(&self) -> Result<ExportSnapshot, ExportError> {
        let source = self.source.clone();
        let source_baseline = ExportSourceBaseline::capture(
            &source.path,
            source.content_fingerprint(),
        )
        .map_err(|_| ExportError::SourceUnavailable)?;
        Ok(ExportSnapshot {
            visible: self.result.visible.clone(),
            layers: self.layers().to_vec(),
            transform_plan: self.transform_plan().clone(),
            visible_len: self.result.visible_len,
            source_path: self.source_path.clone(),
            source,
            source_baseline,
        })
    }
}

impl ExportSnapshot {
    pub fn source_stem(&self) -> String {
        self.source_path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default()
    }

    /// 调用方在创建输出文件前可先用它快速拒绝已过期的源视图。
    pub fn validate_source(&self) -> bool {
        self.source_baseline.validate()
    }

    /// 在前后校验源快照一致性的前提下流式写出导出内容。
    pub fn write_export<W: Write>(
        &self,
        writer: &mut W,
        max_lines: Option<u64>,
        options: &ExportOptions<'_>,
    ) -> Result<ExportSummary, ExportError> {
        if !self.source_baseline.validate() {
            return Err(ExportError::SourceUnavailable);
        }
        let result = core_write_export(
            writer,
            self.visible_len,
            max_lines,
            options,
            |start, count| Ok(self.rows_window(start, count)),
        )
        .map_err(ExportError::Io);
        if !self.source_baseline.validate() {
            return Err(ExportError::SourceUnavailable);
        }
        result
    }

    pub fn rows_window(&self, visual_start: u64, count: usize) -> Vec<(u64, String)> {
        if count == 0 || visual_start >= self.visible_len {
            return Vec::new();
        }
        let end = (visual_start + count as u64).min(self.visible_len);
        let expected = (end - visual_start) as usize;
        let mut out = Vec::with_capacity(expected);
        match &self.visible {
            None => {
                let window = self.source.read_physical_window(visual_start, expected);
                for (offset, maybe_content) in window.into_iter().enumerate() {
                    let Some(raw) = maybe_content else {
                        continue;
                    };
                    let content = format_view_line_with_plan(
                        &raw,
                        self.transform_plan.as_ref(),
                        RENDER_LINE_MAX_BYTES,
                        true,
                    );
                    out.push((visual_start + offset as u64, content));
                }
            }
            Some(visible) => {
                let mut physicals: Vec<u64> = Vec::with_capacity(expected);
                for visual in visual_start..end {
                    if let Some(physical) = visible.select(visual) {
                        physicals.push(physical);
                    }
                }
                let raws = self.source.read_physical_lines(&physicals);
                for (physical, raw) in physicals.into_iter().zip(raws) {
                    let Some(raw) = raw else {
                        continue;
                    };
                    let content = format_view_line_with_plan(
                        &raw,
                        self.transform_plan.as_ref(),
                        RENDER_LINE_MAX_BYTES,
                        true,
                    );
                    out.push((physical, content));
                }
            }
        }
        out
    }

}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{view_line_text_with_plan, AppState};
    use loglayer_core::export::ExportFormat;
    use loglayer_core::export::{write_export, ExportOptions};
    use loglayer_core::layers::{parse_layers, SearchConfig};
    use loglayer_core::plan::compute_plan;
    use serde_json::json;
    use std::io::Write;
    use std::sync::Mutex;

    fn open_with_plan(
        content: &str,
        layers: serde_json::Value,
        search: Option<SearchConfig>,
    ) -> (Session, tempfile::NamedTempFile) {
        let mut f = tempfile::NamedTempFile::new().unwrap();
        f.write_all(content.as_bytes()).unwrap();
        f.flush().unwrap();
        let state = AppState::new();
        let mut session =
            Session::open(&state, "f", f.path().to_str().unwrap(), None).unwrap();
        let layers = parse_layers(&layers).unwrap();
        let plan = compute_plan(&session.source, &layers, search.as_ref(), None).unwrap();
        session.install_layers(layers, "[]".into());
        session.search_config = search;
        session.replace_result(Arc::new(plan));
        // 返回临时文件守卫，导出基线校验要求源文件在测试期间保持存在。
        (session, f)
    }

    #[test]
    fn export_snapshot_windows_match_visible_rows_and_are_bounded() {
        let mut content = String::new();
        for i in 0..2500 {
            content.push_str(&format!(
                "2024-01-15 10:00:{:02} {} payload {}\n",
                i % 60,
                if i % 3 == 0 { "ERROR" } else { "INFO" },
                i
            ));
        }
        let layers = json!([
            {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"ERROR","regex":false}},
            {"id":"t","type":"REPLACE","name":"r","enabled":true,"config":{"find":"payload","replace":"data"}}
        ]);
        let (session, _file) = open_with_plan(&content, layers, None);
        let snapshot = session.export_snapshot().unwrap();
        assert_eq!(snapshot.visible_len, session.visible_len());
        for start in [0u64, 1, 500, 800] {
            let rows = snapshot.rows_window(start, 128);
            let expected = session.read_visible_lines(start, 128);
            let expected_rows: Vec<(u64, String)> = expected
                .into_iter()
                .filter_map(|v| {
                    let obj = v.as_object()?;
                    Some((
                        obj.get("index")?.as_u64()?,
                        obj.get("content")?.as_str()?.to_string(),
                    ))
                })
                .collect();
            assert_eq!(rows, expected_rows, "start={start}");
        }

        let mut out = Vec::new();
        let summary = write_export(
            &mut out,
            snapshot.visible_len,
            Some(500),
            &ExportOptions {
                format: ExportFormat::Txt,
                include_line_numbers: true,
                source_file: &snapshot.source_stem(),
            },
            |start, count| Ok(snapshot.rows_window(start, count)),
        )
        .unwrap();
        assert_eq!(summary.lines_written, 500);
        assert!(summary.truncated);
        let text = String::from_utf8(out).unwrap();
        assert_eq!(text.lines().count(), 500);
        assert!(text.contains("data"));
        assert!(!text.contains("payload"));
    }

    #[test]
    fn empty_snapshot_export_and_metadata() {
        let (session, _file) = open_with_plan("a\nb\n", json!([]), None);
        let snapshot = session.export_snapshot().unwrap();
        assert_eq!(snapshot.rows_window(10, 5), Vec::new());
        let mut out = Vec::new();
        write_export(
            &mut out,
            2,
            None,
            &ExportOptions {
                format: ExportFormat::Csv,
                include_line_numbers: true,
                source_file: &snapshot.source_stem(),
            },
            |start, count| Ok(snapshot.rows_window(start, count)),
        )
        .unwrap();
        let csv = String::from_utf8(out).unwrap();
        assert!(csv.starts_with("line_number,original_index,content\n"));
        assert_eq!(csv.lines().count(), 3);
        let _ = Mutex::new(());
    }

    #[test]
    fn line_content_contract_strips_crlf_truncates_render_and_limits_preview_bytes() {
        let long = "x".repeat(12_000);
        let cjk = "中".repeat(100);
        let content = format!("{long}\r\nsecret short\r\n{cjk}\r\n");
        let layers = json!([{
            "id": "t",
            "type": "TRANSFORM",
            "name": "r",
            "enabled": true,
            "config": {"find": "secret", "replace": "***", "regex": false, "caseSensitive": false, "wholeWord": false}
        }]);
        let search = Some(SearchConfig {
            query: "secret".into(),
            regex: false,
            case_sensitive: false,
            whole_word: false,
            mode: "highlight".into(),
            include_hidden: false,
        });
        let (session, _file) = open_with_plan(&content, layers, search);

        let rows = session.read_visible_lines(0, 3);
        let contents: Vec<String> = rows
            .iter()
            .map(|v| v["content"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(
            contents[0],
            format!("{}... [truncated]", "x".repeat(10_000)),
            "渲染行必须在 10000 字节处截断并追加标记"
        );
        assert_eq!(contents[1], "*** short", "CRLF 的 \\r 必须移除且应用 Transform");
        assert_eq!(contents[2], cjk, "未超长的多字节行不得截断");
        assert!(
            contents.iter().all(|c| !c.contains('\r') && !c.contains('\n')),
            "渲染行内容不得包含 CR/LF: {contents:?}"
        );

        let preview = session.read_lines_by_indices(&[0, 1, 2]);
        assert_eq!(preview[0]["text"], "x".repeat(200));
        assert_eq!(preview[1]["text"], "*** short");
        assert_eq!(
            preview[2]["text"],
            "中".repeat(66),
            "书签预览最多读取 200 字节且不追加截断标记"
        );
        assert!(preview
            .iter()
            .all(|v| v["text"].as_str().unwrap().len() <= 200));
        assert!(preview
            .iter()
            .all(|v| !v["text"].as_str().unwrap().contains('\r')));

        let page = session.search_results_page(0, 5);
        assert_eq!(page.len(), 1);
        assert_eq!(page[0]["content"], "*** short");
        assert!(!page[0]["content"].as_str().unwrap().contains('\r'));

        let snapshot = session.export_snapshot().unwrap();
        let exported: Vec<String> = snapshot
            .rows_window(0, 3)
            .into_iter()
            .map(|(_, c)| c)
            .collect();
        assert_eq!(exported, contents, "导出与渲染读取语义一致");
    }

    #[test]
    fn export_source_baseline_detects_changed_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.log");
        std::fs::write(&path, "alpha\nbeta\n").unwrap();
        let fingerprint = file_content_fingerprint(&path).unwrap();
        let baseline = ExportSourceBaseline::capture(&path, &fingerprint).unwrap();
        assert!(baseline.validate());
        // 同大小原地改写后基线必须失效（不依赖已映射源即可跨平台验证）。
        std::fs::write(&path, "ALPHA\nBETA\n").unwrap();
        assert!(!baseline.validate(), "文件内容/元数据变化后导出基线必须失效");
    }

    #[cfg(unix)]
    #[test]
    fn export_aborts_when_source_changes_during_streaming() {
        let mut content = String::new();
        for i in 0..2500 {
            content.push_str(&format!("2026-01-01 10:00:00 INFO line {i:04} payload\n"));
        }
        let (session, file) = open_with_plan(&content, json!([]), None);
        let snapshot = session.export_snapshot().unwrap();
        let target = file.path().to_path_buf();
        let replacement = tempfile::NamedTempFile::new_in(target.parent().unwrap()).unwrap();
        std::fs::write(replacement.path(), "CHANGED\ncontent\n").unwrap();

        struct MutatingWriter {
            inner: Vec<u8>,
            target: PathBuf,
            replacement: PathBuf,
            mutated: bool,
        }
        impl std::io::Write for MutatingWriter {
            fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
                if !self.mutated {
                    std::fs::rename(&self.replacement, &self.target)?;
                    self.mutated = true;
                }
                self.inner.extend_from_slice(buf);
                Ok(buf.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let mut writer = MutatingWriter {
            inner: Vec::new(),
            target,
            replacement: replacement.path().to_path_buf(),
            mutated: false,
        };
        let options = ExportOptions {
            format: loglayer_core::export::ExportFormat::Txt,
            include_line_numbers: true,
            source_file: "app",
        };
        let error = snapshot.write_export(&mut writer, Some(100), &options).unwrap_err();
        assert!(
            matches!(error, ExportError::SourceUnavailable),
            "导出过程中源变化必须返回 SourceUnavailable: {error:?}"
        );
        assert!(writer.mutated);
    }

    #[test]
    fn export_snapshot_holds_own_transform_plan_across_session_layer_update() {
        use loglayer_core::layers::parse_layers;
        let (mut session, _file) = open_with_plan(
            "foo\n",
            json!([{"id":"t","type":"REPLACE","name":"t","enabled":true,"config":{"find":"foo","replace":"bar"}}]),
            None,
        );
        let snapshot = session.export_snapshot().unwrap();
        assert_eq!(snapshot.rows_window(0, 1), vec![(0, "bar".to_string())]);
        let old_snapshot_plan = snapshot.transform_plan.clone();
        let old_session_plan = session.transform_plan().clone();
        assert!(Arc::ptr_eq(&old_snapshot_plan, &old_session_plan));

        let updated = json!([{"id":"t","type":"REPLACE","name":"t","enabled":true,"config":{"find":"foo","replace":"baz"}}]);
        session.install_layers(parse_layers(&updated).unwrap(), updated.to_string());
        assert!(!Arc::ptr_eq(&old_snapshot_plan, session.transform_plan()));
        assert_eq!(
            snapshot.rows_window(0, 1),
            vec![(0, "bar".to_string())],
            "导出快照必须使用快照时计划，不受会话后续图层修改影响"
        );
        assert_eq!(
            session.export_snapshot().unwrap().rows_window(0, 1),
            vec![(0, "baz".to_string())]
        );
    }

    #[test]
    fn export_snapshot_filtered_sparse_windows_match_reference_across_blocks() {
        let mut content = String::new();
        for i in 0..30_000u32 {
            if i % 6 == 0 {
                content.push_str(&format!(
                    "keep ERROR line {i:05} payload=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n"
                ));
            } else {
                content.push_str(&format!(
                    "hidden INFO line {i:05} payload=bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n"
                ));
            }
        }
        let layers = json!([
            {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"keep"}},
            {"id":"t","type":"REPLACE","name":"t","enabled":true,"config":{"find":"payload","replace":"data"}}
        ]);
        let (session, _file) = open_with_plan(&content, layers, None);
        let snapshot = session.export_snapshot().unwrap();
        assert!(snapshot.source.index.checkpoints.len() >= 2);
        let second_cp = snapshot.source.index.checkpoints[1].line;
        let start_visible = (second_cp / 6).saturating_sub(20);
        for (start, count) in [
            (start_visible, 100usize),
            (0, 50),
            (snapshot.visible_len.saturating_sub(5), 20),
            (0, 0),
            (snapshot.visible_len, 5),
        ] {
            let expected: Vec<(u64, String)> = if count == 0 || start >= snapshot.visible_len {
                Vec::new()
            } else {
                let visible = snapshot.visible.as_ref().unwrap();
                let end = (start + count as u64).min(snapshot.visible_len);
                (start..end)
                    .filter_map(|visual| {
                        let physical = visible.select(visual)?;
                        let text = view_line_text_with_plan(
                            &snapshot.source,
                            snapshot.transform_plan.as_ref(),
                            physical,
                            RENDER_LINE_MAX_BYTES,
                            true,
                        )?;
                        Some((physical, text))
                    })
                    .collect()
            };
            assert_eq!(
                snapshot.rows_window(start, count),
                expected,
                "start={start} count={count}"
            );
        }

        let (plain, _plain_file) = open_with_plan(&content, json!([]), None);
        let plain_snapshot = plain.export_snapshot().unwrap();
        let rows = plain_snapshot.rows_window(100, 20);
        let expected_plain: Vec<(u64, String)> = (100..120)
            .map(|physical| {
                let content = view_line_text_with_plan(
                    &plain.source,
                    plain.transform_plan().as_ref(),
                    physical,
                    RENDER_LINE_MAX_BYTES,
                    true,
                )
                .unwrap();
                (physical, content)
            })
            .collect();
        assert_eq!(rows, expected_plain);
    }
}
