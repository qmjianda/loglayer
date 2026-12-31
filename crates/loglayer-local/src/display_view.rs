//! 会话折叠显示模型到协议 DTO 的适配与按需渲染。

use crate::state::{format_view_line_with_plan, Session, RENDER_LINE_MAX_BYTES};
use loglayer_core::bitmap::LineBitmap;
use loglayer_core::display::{DisplayRow as CoreDisplayRow, RevealOutcome};
use loglayer_core::plan::PlanResult;
use loglayer_core::render::render_line_with_plan;
use loglayer_protocol::{DisplayLayout, DisplayRow, FoldInfo, RenderSegment, RowStyleTokens};
use std::sync::Arc;

impl Session {
    /// 替换当前计划；仅当计划结果确实变化（非同一缓存结果引用）时重置折叠显示状态。
    /// 相同视图的重复同步（例如管线完成后的二次 syncAll）保留用户展开状态。
    pub fn replace_result(&mut self, result: Arc<PlanResult>) {
        if !Arc::ptr_eq(&self.result, &result) {
            self.display.reset_for_plan(&result);
        }
        self.result = result;
        self.refresh_effective_matches();
    }

    pub fn effective_matches(&self) -> &LineBitmap {
        &self.effective_matches
    }

    /// 按当前搜索配置与折叠布局重算有效匹配集。
    /// include_hidden=true 或搜索过滤模式：沿用原始匹配（原始匹配在过滤模式已收敛到可见集）；
    /// include_hidden=false 且仅高亮模式：匹配限制到当前显示的真实行（可见行 + 已展开隐藏段）。
    pub fn refresh_effective_matches(&mut self) {
        let mask_to_displayed = self
            .search_config
            .as_ref()
            .map(|cfg| !cfg.include_hidden && cfg.mode != "filter" && !cfg.query.is_empty())
            .unwrap_or(false);
        if !mask_to_displayed {
            self.effective_matches = self.result.matches.clone();
            return;
        }
        let raw = self.result.matches.clone();
        let Some(visible) = self.result.visible.clone() else {
            // 物理全可见：不存在折叠隐藏段，原始匹配即全部显示行匹配
            self.effective_matches = raw;
            return;
        };
        if raw.is_empty() {
            self.effective_matches = raw;
            return;
        }
        let visible_matches = raw.and(&visible);
        let mut expanded_matches = Vec::new();
        for run in self.display.expanded_runs() {
            let start_rank = raw.rank_lt(run.start);
            let end_rank = raw.rank_lt(run.end);
            for rank in start_rank..end_rank {
                if let Some(line) = raw.select(rank) {
                    expanded_matches.push(line);
                }
            }
        }
        if expanded_matches.is_empty() {
            self.effective_matches = Arc::new(visible_matches);
            return;
        }
        let expanded_bitmap =
            LineBitmap::from_sorted_indices(self.result.universe, expanded_matches);
        self.effective_matches = Arc::new(visible_matches.or(&expanded_bitmap));
    }

    pub fn display_layout(&self) -> DisplayLayout {
        let layout = self.display.layout();
        DisplayLayout {
            display_len: layout.display_len,
            hidden_run_count: layout.hidden_run_count,
            expanded_run_count: layout.expanded_run_count,
            layout_revision: layout.layout_revision,
            search_match_count: self.match_len() as u64,
        }
    }

    pub fn set_hidden_run_expanded(
        &mut self,
        run_start: u64,
        expanded: bool,
    ) -> Result<bool, loglayer_core::source::CoreError> {
        let changed = self.display.set_expanded(run_start, expanded)?;
        if changed {
            self.refresh_effective_matches();
        }
        Ok(changed)
    }

    pub fn collapse_all_hidden_runs(&mut self) -> bool {
        let changed = self.display.collapse_all();
        if changed {
            self.refresh_effective_matches();
        }
        changed
    }

    pub fn reveal_physical_line(&mut self, physical_index: u64) -> Option<RevealOutcome> {
        let outcome = self.display.reveal_physical(physical_index);
        if outcome.map(|item| item.changed).unwrap_or(false) {
            self.refresh_effective_matches();
        }
        outcome
    }

    fn rendered_display_parts(
        &self,
        physical: u64,
        text: &str,
    ) -> (Vec<RenderSegment>, Option<RowStyleTokens>) {
        let rendered = render_line_with_plan(physical, text, self.render_plan().as_ref());
        let segments = rendered
            .segments
            .into_iter()
            .map(|segment| RenderSegment {
                start: segment.start as u64,
                end: segment.end as u64,
                style_token: segment.style_token,
            })
            .collect();
        let row_style = rendered.row_style.map(|style| RowStyleTokens {
            background_token: style.background_token,
            color_token: style.color_token,
        });
        (segments, row_style)
    }

    /// 读取显示行窗口：占位行仅返回折叠元数据，不读取源文本；真实行（可见或展开上下文）按需渲染。
    /// 一次批量读取窗口内实际显示/展开的物理行（共享检查点感知游标），只解码目标行；
    /// 隐藏间隙行既不进入批量请求也不解码/渲染，占位行不消耗批量槽位。
    pub fn read_display_rows(&self, start_row: u64, count: usize) -> Vec<Option<DisplayRow>> {
        if count == 0 {
            return Vec::new();
        }
        let core_rows = self.display.row_window(start_row, count);
        let physicals: Vec<u64> = core_rows
            .iter()
            .filter_map(|row| match row {
                CoreDisplayRow::Line { physical, .. } => Some(*physical),
                CoreDisplayRow::Placeholder { .. } => None,
            })
            .collect();
        let raws = self.source.read_physical_lines(&physicals);
        let mut out = Vec::with_capacity(core_rows.len());
        let mut line_slot = 0usize;
        for core_row in &core_rows {
            match core_row {
                CoreDisplayRow::Placeholder { run_start, run_len } => {
                    out.push(Some(DisplayRow::FoldPlaceholder {
                        run_start: *run_start,
                        run_len: *run_len,
                    }));
                }
                CoreDisplayRow::Line {
                    physical,
                    visual_index,
                    hidden,
                    fold,
                } => {
                    let raw = raws.get(line_slot);
                    line_slot += 1;
                    let Some(Some(raw)) = raw else {
                        out.push(None);
                        continue;
                    };
                    let text = format_view_line_with_plan(
                        raw,
                        self.transform_plan().as_ref(),
                        RENDER_LINE_MAX_BYTES,
                        true,
                    );
                    let (segments, row_style) = self.rendered_display_parts(*physical, &text);
                    out.push(Some(DisplayRow::Line {
                        index: *physical,
                        content: text,
                        segments,
                        row_style,
                        visual_index: *visual_index,
                        hidden: *hidden,
                        fold: fold.map(|control| FoldInfo {
                            run_start: control.run_start,
                            run_len: control.run_len,
                            expanded: control.expanded,
                        }),
                    }));
                }
            }
        }
        out
    }

    /// 搜索匹配 rank -> 物理行（matches 位图本身存储物理行）。
    pub fn search_match_rank_to_physical(&self, rank: i64) -> i64 {
        if rank < 0 {
            return -1;
        }
        self.effective_matches
            .select(rank as u64)
            .map(|line| line as i64)
            .unwrap_or(-1)
    }

    /// 从当前物理行出发按物理顺序查找下一/上一搜索匹配 rank。
    pub fn nearest_search_rank_at_physical(&self, physical_index: i64, direction: &str) -> i64 {
        let matches = &self.effective_matches;
        if matches.is_empty() {
            return -1;
        }
        let rank_le = if physical_index < 0 {
            0u64
        } else {
            matches.rank_lt(physical_index as u64 + 1)
        };
        if direction == "next" {
            if rank_le < matches.count() {
                rank_le as i64
            } else {
                0
            }
        } else {
            let mut target = rank_le as i64 - 1;
            if target >= 0 && matches.select(target as u64) == Some(physical_index.max(0) as u64) {
                target -= 1;
            }
            if target >= 0 {
                target
            } else {
                matches.len() as i64 - 1
            }
        }
    }

    /// 从当前物理行出发按物理顺序查找上一/下一书签的物理行。
    pub fn nearest_bookmark_physical(&self, physical_index: i64, direction: &str) -> i64 {
        if self.bookmarks.is_empty() {
            return -1;
        }
        let line_count = self.source.line_count();
        let mut keys: Vec<u64> = self
            .bookmarks
            .keys()
            .copied()
            .map(|key| self.resolved_bookmark_line(key))
            .filter(|&idx| idx < line_count)
            .collect();
        keys.sort_unstable();
        keys.dedup();
        if keys.is_empty() {
            return -1;
        }
        let target = if direction == "next" {
            keys.iter()
                .copied()
                .find(|&k| k as i64 > physical_index)
                .unwrap_or(keys[0])
        } else {
            keys.iter()
                .rev()
                .copied()
                .find(|&k| (k as i64) < physical_index)
                .unwrap_or(*keys.last().unwrap())
        };
        target as i64
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::AppState;
    use std::io::Write;

    #[test]
    fn read_display_rows_batches_window_across_sparse_checkpoint() {
        let mut file = tempfile::NamedTempFile::new().unwrap();
        let mut content = String::new();
        for i in 0..60_000u64 {
            content.push_str(&format!("line {i:05} payload\n"));
        }
        file.write_all(content.as_bytes()).unwrap();
        file.flush().unwrap();

        let state = AppState::new();
        let session = Session::open(&state, "f", file.path().to_str().unwrap(), None).unwrap();
        assert!(session.source.line_count() > 50_000);
        let rows = session.read_display_rows(50_000, 30);
        assert_eq!(rows.len(), 30);
        for (offset, row) in rows.into_iter().enumerate() {
            match row.expect("line row") {
                DisplayRow::Line {
                    index,
                    content,
                    visual_index,
                    hidden,
                    fold,
                    ..
                } => {
                    assert_eq!(index, 50_000 + offset as u64);
                    assert_eq!(content, format!("line {:05} payload", 50_000 + offset));
                    assert_eq!(visual_index, Some(50_000 + offset as u64));
                    assert!(!hidden);
                    assert!(fold.is_none());
                }
                other => panic!("unexpected row: {other:?}"),
            }
        }
    }

    #[test]
    fn display_rows_reuse_plans_and_refresh_on_layer_and_json_info_changes() {
        use loglayer_core::json_data::detect_json_lines;
        use loglayer_core::layers::parse_layers;
        use serde_json::json;

        let mut file = tempfile::NamedTempFile::new().unwrap();
        file.write_all(b"ERROR one\nINFO two\n").unwrap();
        file.flush().unwrap();
        let state = AppState::new();
        let mut session = Session::open(&state, "f", file.path().to_str().unwrap(), None).unwrap();

        let empty = session.read_display_rows(0, 2);
        assert!(empty.iter().all(|row| match row {
            Some(DisplayRow::Line { segments, .. }) => segments.is_empty(),
            _ => false,
        }));

        let red = json!([{"id":"h","type":"HIGHLIGHT","name":"h","enabled":true,"config":{"query":"ERROR","color":"#ff0000"}}]);
        session.install_layers(parse_layers(&red).unwrap(), red.to_string());
        let p1 = session.render_plan().clone();
        let t1 = session.transform_plan().clone();
        let rows = session.read_display_rows(0, 2);
        let Some(DisplayRow::Line { segments, .. }) = rows[0].as_ref() else { panic!("line row") };
        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].style_token, "highlight|#ff0000|100|0");
        let _ = session.read_display_rows(0, 2);
        assert!(Arc::ptr_eq(&p1, session.render_plan()), "未变更视图应复用 RenderPlan");
        assert!(Arc::ptr_eq(&t1, session.transform_plan()), "未变更视图应复用 TransformPlan");

        // 仅颜色变化（SetDecorations/CommitPlan 共用 install_layers）必须刷新样式 token。
        let green = json!([{"id":"h","type":"HIGHLIGHT","name":"h","enabled":true,"config":{"query":"ERROR","color":"#00ff00"}}]);
        session.install_layers(parse_layers(&green).unwrap(), green.to_string());
        assert!(!Arc::ptr_eq(&p1, session.render_plan()));
        let rows = session.read_display_rows(0, 2);
        let Some(DisplayRow::Line { segments, .. }) = rows[0].as_ref() else { panic!("line row") };
        assert_eq!(segments[0].style_token, "highlight|#00ff00|100|0");

        // 变换层变化必须更新 content 与 TransformPlan，并覆盖 visible/preview 共享路径。
        let replace = json!([{"id":"t","type":"REPLACE","name":"t","enabled":true,"config":{"find":"one","replace":"ONE"}}]);
        session.install_layers(parse_layers(&replace).unwrap(), replace.to_string());
        let t2 = session.transform_plan().clone();
        assert!(!Arc::ptr_eq(&t1, &t2));
        let rows = session.read_display_rows(0, 2);
        let Some(DisplayRow::Line { content, .. }) = rows[0].as_ref() else { panic!("line row") };
        assert_eq!(content, "ERROR ONE");
        let visible = session.read_visible_lines(0, 2);
        assert_eq!(visible[0]["content"], "ERROR ONE");
        let preview = session.read_lines_by_indices(&[0]);
        assert_eq!(preview[0]["text"], "ERROR ONE");

        // 打开 JSONL 文件（无显式图层）即编译自动结构化计划；json_info 变化时计划重建。
        let mut json_file = tempfile::NamedTempFile::new().unwrap();
        json_file.write_all(b"{\"a\":1}\n").unwrap();
        json_file.flush().unwrap();
        let mut json_session =
            Session::open(&state, "j", json_file.path().to_str().unwrap(), None).unwrap();
        let info = detect_json_lines(vec!["{\"a\":1}".to_string()]);
        let non_json = detect_json_lines(vec!["plain".to_string()]);
        assert!(info.is_json_lines && !non_json.is_json_lines);
        let p_json = json_session.render_plan().clone();
        let rows = json_session.read_display_rows(0, 1);
        let Some(DisplayRow::Line { segments, .. }) = rows[0].as_ref() else { panic!("line row") };
        assert!(!segments.is_empty(), "打开 JSONL 后自动结构化必须走预编译计划");
        let _ = json_session.read_display_rows(0, 1);
        assert!(Arc::ptr_eq(&p_json, json_session.render_plan()));
        json_session.set_json_info(non_json);
        assert!(!Arc::ptr_eq(&p_json, json_session.render_plan()));
        let rows = json_session.read_display_rows(0, 1);
        let Some(DisplayRow::Line { segments, .. }) = rows[0].as_ref() else { panic!("line row") };
        assert!(segments.is_empty());
        let p_plain = json_session.render_plan().clone();
        json_session.set_json_info(info);
        assert!(!Arc::ptr_eq(&p_plain, json_session.render_plan()));
        let rows = json_session.read_display_rows(0, 1);
        let Some(DisplayRow::Line { segments, .. }) = rows[0].as_ref() else { panic!("line row") };
        assert!(!segments.is_empty());
    }

    #[test]
    fn display_rows_merges_small_hidden_gaps_without_changing_visible_rows() {
        use loglayer_core::layers::parse_layers;
        use loglayer_core::plan::compute_plan;
        use serde_json::json;

        let mut content = String::new();
        for i in 0..60u32 {
            if i % 6 == 4 || i % 6 == 5 {
                content.push_str(&format!("hidden line {i}\n"));
            } else {
                content.push_str(&format!("keep ERROR line {i}\n"));
            }
        }
        let mut file = tempfile::NamedTempFile::new().unwrap();
        file.write_all(content.as_bytes()).unwrap();
        file.flush().unwrap();
        let state = AppState::new();
        let mut session = Session::open(&state, "f", file.path().to_str().unwrap(), None).unwrap();
        let layers_value = json!([
            {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"keep"}},
            {"id":"h","type":"HIGHLIGHT","name":"h","enabled":true,"config":{"query":"ERROR","color":"#ff0000"}}
        ]);
        let layers = parse_layers(&layers_value).unwrap();
        let plan = compute_plan(&session.source, &layers, None, None).unwrap();
        session.install_layers(layers, layers_value.to_string());
        session.replace_result(Arc::new(plan));
        let rows = session.read_display_rows(0, 40);
        assert_eq!(rows.len(), 40);
        let mut expected_physical = 0u64;
        for (visual, row) in rows.iter().enumerate() {
            match row.as_ref().expect("line row") {
                DisplayRow::Line {
                    index,
                    content,
                    visual_index,
                    segments,
                    ..
                } => {
                    let expected_line = format!("keep ERROR line {expected_physical}");
                    assert_eq!(*index, expected_physical, "visual={visual}");
                    assert_eq!(content, &expected_line);
                    assert_eq!(*visual_index, Some(visual as u64));
                    assert_eq!(segments.len(), 1);
                    assert_eq!(segments[0].style_token, "highlight|#ff0000|100|0");
                    expected_physical += 1;
                    // 跳过被 FILTER 隐藏的行；6 行周期中 4 行可见。
                    while expected_physical % 6 == 4 || expected_physical % 6 == 5 {
                        expected_physical += 1;
                    }
                }
                other => panic!("unexpected row: {other:?}"),
            }
        }
    }

    fn reference_display_rows(
        session: &Session,
        start_row: u64,
        count: usize,
    ) -> Vec<Option<DisplayRow>> {
        session
            .display
            .row_window(start_row, count)
            .into_iter()
            .map(|row| match row {
                CoreDisplayRow::Placeholder { run_start, run_len } => {
                    Some(DisplayRow::FoldPlaceholder { run_start, run_len })
                }
                CoreDisplayRow::Line {
                    physical,
                    visual_index,
                    hidden,
                    fold,
                } => {
                    let raw = session.source.read_physical(physical)?;
                    let text = format_view_line_with_plan(
                        &raw,
                        session.transform_plan().as_ref(),
                        RENDER_LINE_MAX_BYTES,
                        true,
                    );
                    let (segments, row_style) =
                        session.rendered_display_parts(physical, &text);
                    Some(DisplayRow::Line {
                        index: physical,
                        content: text,
                        segments,
                        row_style,
                        visual_index,
                        hidden,
                        fold: fold.map(|control| FoldInfo {
                            run_start: control.run_start,
                            run_len: control.run_len,
                            expanded: control.expanded,
                        }),
                    })
                }
            })
            .collect()
    }

    #[test]
    fn display_rows_large_gaps_placeholders_and_expanded_runs_match_reference() {
        use loglayer_core::layers::parse_layers;
        use loglayer_core::plan::compute_plan;
        use serde_json::json;

        let mut content = String::new();
        for i in 0..120u32 {
            if i % 10 == 9 {
                content.push_str(&format!("keep ERROR line {i}\n"));
            } else {
                content.push_str(&format!("hidden line {i}\n"));
            }
        }
        let mut file = tempfile::NamedTempFile::new().unwrap();
        file.write_all(content.as_bytes()).unwrap();
        file.flush().unwrap();
        let state = AppState::new();
        let mut session =
            Session::open(&state, "f", file.path().to_str().unwrap(), None).unwrap();
        let layers_value = json!([
            {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"keep"}},
            {"id":"h","type":"HIGHLIGHT","name":"h","enabled":true,"config":{"query":"ERROR","color":"#ff0000"}}
        ]);
        let layers = parse_layers(&layers_value).unwrap();
        let plan = compute_plan(&session.source, &layers, None, None).unwrap();
        session.install_layers(layers, layers_value.to_string());
        session.replace_result(Arc::new(plan));

        for (start_row, count) in [(0u64, 8usize), (0, 3), (1, 5), (7, 6), (50, 20)] {
            assert_eq!(
                session.read_display_rows(start_row, count),
                reference_display_rows(&session, start_row, count),
                "start_row={start_row} count={count}"
            );
        }
        let rows = session.read_display_rows(0, 5);
        assert_eq!(
            rows[0],
            Some(DisplayRow::FoldPlaceholder {
                run_start: 0,
                run_len: 9,
            })
        );
        match rows[1].as_ref().expect("first visible line") {
            DisplayRow::Line {
                index,
                fold,
                hidden,
                visual_index,
                ..
            } => {
                assert_eq!(*index, 9);
                assert!(!*hidden);
                assert_eq!(*visual_index, Some(0));
                let fold = fold.expect("fold metadata on line before hidden run");
                assert_eq!(fold.run_start, 10);
                assert_eq!(fold.run_len, 9);
                assert!(!fold.expanded);
            }
            other => panic!("unexpected second row: {other:?}"),
        }
        match rows[2].as_ref().expect("line 19") {
            DisplayRow::Line { index, .. } => assert_eq!(*index, 19),
            other => panic!("unexpected third row: {other:?}"),
        }

        assert!(session.set_hidden_run_expanded(10, true).unwrap());
        for (start_row, count) in [(0u64, 15usize), (1, 12), (2, 5), (0, 0), (500, 10)] {
            assert_eq!(
                session.read_display_rows(start_row, count),
                reference_display_rows(&session, start_row, count),
                "expanded start_row={start_row} count={count}"
            );
        }
        let expanded = session.read_display_rows(0, 12);
        assert_eq!(
            expanded[0],
            Some(DisplayRow::FoldPlaceholder {
                run_start: 0,
                run_len: 9,
            })
        );
        match expanded[1].as_ref().expect("visible line 9") {
            DisplayRow::Line { index, fold, .. } => {
                assert_eq!(*index, 9);
                assert!(fold.expect("fold after line 9").expanded);
            }
            other => panic!("unexpected expanded line9 row: {other:?}"),
        }
        for (offset, row) in expanded[2..11].iter().enumerate() {
            match row.as_ref().expect("expanded hidden line") {
                DisplayRow::Line {
                    index,
                    hidden,
                    visual_index,
                    content,
                    fold,
                    ..
                } => {
                    assert_eq!(*index, offset as u64 + 10);
                    assert!(*hidden);
                    assert_eq!(*visual_index, None);
                    assert!(fold.is_none());
                    assert_eq!(content, &format!("hidden line {}", offset + 10));
                }
                other => panic!("unexpected expanded row: {other:?}"),
            }
        }
        match expanded[11].as_ref().expect("visible line 19") {
            DisplayRow::Line { index, hidden, .. } => {
                assert_eq!(*index, 19);
                assert!(!*hidden);
            }
            other => panic!("unexpected line19 row: {other:?}"),
        }
    }

    #[test]
    fn display_rows_filtered_sparse_multi_block_matches_reference() {
        use loglayer_core::layers::parse_layers;
        use loglayer_core::plan::compute_plan;
        use serde_json::json;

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
        let mut file = tempfile::NamedTempFile::new().unwrap();
        file.write_all(content.as_bytes()).unwrap();
        file.flush().unwrap();
        let state = AppState::new();
        let mut session =
            Session::open(&state, "f", file.path().to_str().unwrap(), None).unwrap();
        assert!(session.source.index.checkpoints.len() >= 2);
        let layers_value = json!([
            {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"keep"}},
            {"id":"t","type":"REPLACE","name":"t","enabled":true,"config":{"find":"payload","replace":"data"}}
        ]);
        let layers = parse_layers(&layers_value).unwrap();
        let plan = compute_plan(&session.source, &layers, None, None).unwrap();
        session.install_layers(layers, layers_value.to_string());
        session.replace_result(Arc::new(plan));
        let second_cp = session.source.index.checkpoints[1].line;
        let start_visible = (second_cp / 6).saturating_sub(30);
        assert!(start_visible + 100 < session.visible_len());
        for (start_row, count) in [
            (start_visible, 100usize),
            (0, 50),
            (session.visible_len() - 10, 20),
        ] {
            assert_eq!(
                session.read_display_rows(start_row, count),
                reference_display_rows(&session, start_row, count),
                "start_row={start_row} count={count}"
            );
        }
    }
}
