//! 会话折叠显示模型到协议 DTO 的适配与按需渲染。

use crate::state::{format_view_line, Session, RENDER_LINE_MAX_BYTES};
use loglayer_core::bitmap::LineBitmap;
use loglayer_core::display::{DisplayRow as CoreDisplayRow, RevealOutcome};
use loglayer_core::plan::PlanResult;
use loglayer_core::render::render_line_content;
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
        let rendered = render_line_content(
            physical,
            text,
            &self.render_layers,
            self.json_info.is_json_lines,
        );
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
    /// 连续物理行使用 `read_physical_window` 批量顺序解码，避免逐行 `raw_line` 从稀疏检查点重复扫描。
    pub fn read_display_rows(&self, start_row: u64, count: usize) -> Vec<Option<DisplayRow>> {
        if count == 0 {
            return Vec::new();
        }
        let core_rows = self.display.row_window(start_row, count);
        let mut out = Vec::with_capacity(core_rows.len());
        let mut idx = 0usize;
        while idx < core_rows.len() {
            match &core_rows[idx] {
                CoreDisplayRow::Placeholder { run_start, run_len } => {
                    out.push(Some(DisplayRow::FoldPlaceholder {
                        run_start: *run_start,
                        run_len: *run_len,
                    }));
                    idx += 1;
                }
                CoreDisplayRow::Line { physical, .. } => {
                    let start_physical = *physical;
                    let mut end = idx + 1;
                    while end < core_rows.len() {
                        match &core_rows[end] {
                            CoreDisplayRow::Line { physical, .. }
                                if *physical == start_physical + (end - idx) as u64 =>
                            {
                                end += 1;
                            }
                            _ => break,
                        }
                    }
                    let window = self.source.read_physical_window(start_physical, end - idx);
                    for (offset, raw) in window.into_iter().enumerate() {
                        let core_row = &core_rows[idx + offset];
                        let CoreDisplayRow::Line {
                            physical,
                            visual_index,
                            hidden,
                            fold,
                        } = core_row
                        else {
                            unreachable!("contiguous group only contains line rows");
                        };
                        let Some(raw) = raw else {
                            out.push(None);
                            continue;
                        };
                        let text =
                            format_view_line(&raw, &self.layers, RENDER_LINE_MAX_BYTES, true);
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
                    idx = end;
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
}
