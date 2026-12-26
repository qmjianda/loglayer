//! 导出视图快照：在会话锁内取不可变源/结果/图层快照，随后锁外流式读取窗口。

use crate::state::{
    format_view_line, view_line_text, Session, RENDER_LINE_MAX_BYTES,
};
use loglayer_core::bitmap::LineBitmap;
use loglayer_core::layers::LayerSpec;
use loglayer_core::source::SourceFile;
use std::path::PathBuf;
use std::sync::Arc;

pub struct ExportSnapshot {
    pub source: Arc<SourceFile>,
    pub visible: Option<Arc<LineBitmap>>,
    pub layers: Vec<LayerSpec>,
    pub visible_len: u64,
    pub source_path: PathBuf,
}

impl Session {
    pub fn export_snapshot(&self) -> ExportSnapshot {
        ExportSnapshot {
            source: self.source.clone(),
            visible: self.result.visible.clone(),
            layers: self.layers.clone(),
            visible_len: self.result.visible_len,
            source_path: self.source_path.clone(),
        }
    }
}

impl ExportSnapshot {
    pub fn source_stem(&self) -> String {
        self.source_path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default()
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
                    let content = format_view_line(
                        &raw,
                        &self.layers,
                        RENDER_LINE_MAX_BYTES,
                        true,
                    );
                    out.push((visual_start + offset as u64, content));
                }
            }
            Some(visible) => {
                for visual in visual_start..end {
                    let Some(physical) = visible.select(visual) else {
                        continue;
                    };
                    let Some(content) = view_line_text(
                        &self.source,
                        &self.layers,
                        physical,
                        RENDER_LINE_MAX_BYTES,
                        true,
                    ) else {
                        continue;
                    };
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
    use crate::state::AppState;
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
    ) -> Session {
        let mut f = tempfile::NamedTempFile::new().unwrap();
        f.write_all(content.as_bytes()).unwrap();
        f.flush().unwrap();
        let state = AppState::new();
        let mut session =
            Session::open(&state, "f", f.path().to_str().unwrap(), None).unwrap();
        // 保持临时文件存活：复制一份源到持久临时路径
        let persisted = tempfile::NamedTempFile::new().unwrap();
        std::fs::copy(f.path(), persisted.path()).unwrap();
        let source = Arc::new(
            SourceFile::open(persisted.path(), persisted.path(), false, None, 2).unwrap(),
        );
        let layers = parse_layers(&layers).unwrap();
        let plan = compute_plan(&source, &layers, search.as_ref(), None).unwrap();
        session.source = source;
        session.layers = layers;
        session.search_config = search;
        session.result = Arc::new(plan);
        // 防止 persisted 提前删除：将路径改为 "/proc/self/fd"? 测试中仅使用内存快照读取已 mmap 的文件，
        // mmap 在文件删除后仍有效。
        drop(persisted);
        session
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
        let session = open_with_plan(&content, layers, None);
        let snapshot = session.export_snapshot();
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
        let session = open_with_plan("a\nb\n", json!([]), None);
        let snapshot = session.export_snapshot();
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
        });
        let session = open_with_plan(&content, layers, search);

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

        let snapshot = session.export_snapshot();
        let exported: Vec<String> = snapshot
            .rows_window(0, 3)
            .into_iter()
            .map(|(_, c)| c)
            .collect();
        assert_eq!(exported, contents, "导出与渲染读取语义一致");
    }
}
