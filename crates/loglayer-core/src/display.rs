//! 折叠显示模型：基于可见位图按需计算隐藏段与显示行坐标，不物化补集位图或全量隐藏段列表。

use crate::bitmap::LineBitmap;
use crate::plan::PlanResult;
use crate::source::CoreError;
use std::collections::BTreeSet;
use std::sync::Arc;

/// 零段（隐藏段）分块大小：4096 物理行 = 64 个 u64 word，块边界与 word 对齐。
const HIDDEN_RUN_BLOCK_LINES: u64 = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HiddenRun {
    /// 起始物理行（0-based，含）。
    pub start: u64,
    /// 结束物理行（0-based，不含）。
    pub end: u64,
}

impl HiddenRun {
    pub fn len(&self) -> u64 {
        self.end.saturating_sub(self.start)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn contains(&self, line: u64) -> bool {
        self.start <= line && line < self.end
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FoldControl {
    pub run_start: u64,
    pub run_len: u64,
    pub expanded: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DisplayRow {
    Line {
        physical: u64,
        visual_index: Option<u64>,
        hidden: bool,
        fold: Option<FoldControl>,
    },
    Placeholder {
        run_start: u64,
        run_len: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayLayout {
    pub display_len: u64,
    pub hidden_run_count: u64,
    pub expanded_run_count: u64,
    pub layout_revision: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RevealOutcome {
    pub display_index: u64,
    pub changed: bool,
}

/// 隐藏段只读索引：仅保存零段块前缀与可见位图引用，不物化全量 run 列表或补集位图。
#[derive(Debug, Clone)]
pub struct HiddenRunIndex {
    universe: u64,
    visible: Option<Arc<LineBitmap>>,
    block_prefix: Vec<u64>,
    run_count: u64,
}

impl HiddenRunIndex {
    pub fn new(universe: u64, visible: Option<Arc<LineBitmap>>) -> Self {
        if universe == 0 || visible.is_none() {
            return Self {
                universe,
                visible,
                block_prefix: vec![0],
                run_count: 0,
            };
        }
        let bitmap = visible.as_ref().expect("checked above");
        let counts = bitmap.hidden_run_starts_per_block(HIDDEN_RUN_BLOCK_LINES);
        let mut block_prefix = Vec::with_capacity(counts.len() + 1);
        block_prefix.push(0);
        let mut acc = 0u64;
        for count in counts {
            acc += count;
            block_prefix.push(acc);
        }
        Self {
            universe,
            visible,
            run_count: acc,
            block_prefix,
        }
    }

    pub fn run_count(&self) -> u64 {
        self.run_count
    }

    fn run_end_for_start(&self, start: u64) -> Option<u64> {
        let bitmap = self.visible.as_ref()?;
        let before = bitmap.rank_lt(start);
        if before < bitmap.count() {
            bitmap.select(before)
        } else {
            Some(self.universe)
        }
    }

    /// 返回第 `index` 个（0-based）隐藏段。
    pub fn run_at(&self, index: u64) -> Option<HiddenRun> {
        if index >= self.run_count {
            return None;
        }
        let bitmap = self.visible.as_ref()?;
        let block = self
            .block_prefix
            .partition_point(|&prefix| prefix <= index)
            .saturating_sub(1);
        let ordinal = index - self.block_prefix[block];
        let start =
            bitmap.hidden_run_start_in_block(HIDDEN_RUN_BLOCK_LINES, block as u64, ordinal)?;
        let end = self.run_end_for_start(start)?;
        (end > start).then_some(HiddenRun { start, end })
    }

    /// 返回包含指定物理行的隐藏段（若该行当前可见/越界则 None）。
    pub fn run_containing(&self, line: u64) -> Option<HiddenRun> {
        if line >= self.universe {
            return None;
        }
        let bitmap = self.visible.as_ref()?;
        if bitmap.contains(line) {
            return None;
        }
        let before = bitmap.rank_lt(line);
        let start = if before == 0 {
            0
        } else {
            bitmap.select(before - 1)?.saturating_add(1)
        };
        let end = if before < bitmap.count() {
            bitmap.select(before)?
        } else {
            self.universe
        };
        (start <= line && line < end).then_some(HiddenRun { start, end })
    }

    /// 若指定物理行恰为隐藏段起点则返回该隐藏段。
    pub fn run_starting_at(&self, line: u64) -> Option<HiddenRun> {
        let run = self.run_containing(line)?;
        (run.start == line).then_some(run)
    }

    /// 返回紧跟在指定可见物理行之后的隐藏段（下一物理行必须被隐藏）。
    pub fn run_after_visible(&self, physical: u64) -> Option<HiddenRun> {
        let bitmap = self.visible.as_ref()?;
        if physical >= self.universe || !bitmap.contains(physical) {
            return None;
        }
        let next = physical.checked_add(1)?;
        if next >= self.universe {
            return None;
        }
        self.run_starting_at(next)
    }
}

#[derive(Debug, Clone)]
struct Contribution {
    run: HiddenRun,
    placeholder: bool,
    rows: u64,
    display_start: u64,
    rows_before: u64,
}

/// 每文件会话的折叠显示状态：可见结果之上叠加临时展开的隐藏段。
#[derive(Debug, Clone)]
pub struct DisplayState {
    universe: u64,
    visible: Option<Arc<LineBitmap>>,
    visible_len: u64,
    hidden: HiddenRunIndex,
    expanded: BTreeSet<u64>,
    contributions: Vec<Contribution>,
    display_len: u64,
    layout_revision: u64,
}

impl DisplayState {
    pub fn new(plan: &PlanResult) -> Self {
        let mut state = Self {
            universe: plan.universe,
            visible: plan.visible.clone(),
            visible_len: plan.visible_len,
            hidden: HiddenRunIndex::new(plan.universe, plan.visible.clone()),
            expanded: BTreeSet::new(),
            contributions: Vec::new(),
            display_len: 0,
            layout_revision: 0,
        };
        state.rebuild_contributions();
        state
    }

    /// 同步新的计划结果：若可见集合（显示几何基础）未变化则保留当前展开状态与布局修订号，
    /// 仅替换底层引用；搜索查询变化、装饰层变化或重复应用同一视图不应收起用户展开的折叠段。
    /// 可见集合实际变化时重置为全部折叠并递增布局修订号。
    pub fn reset_for_plan(&mut self, plan: &PlanResult) {
        let same_visible = self.universe == plan.universe
            && self.visible_len == plan.visible_len
            && match (&self.visible, &plan.visible) {
                (None, None) => true,
                (Some(current), Some(next)) => Arc::ptr_eq(current, next) || current == next,
                _ => false,
            };
        if same_visible {
            return;
        }
        self.universe = plan.universe;
        self.visible = plan.visible.clone();
        self.visible_len = plan.visible_len;
        self.hidden = HiddenRunIndex::new(plan.universe, plan.visible.clone());
        self.expanded.clear();
        self.rebuild_contributions();
        self.layout_revision = self.layout_revision.wrapping_add(1);
    }

    pub fn layout(&self) -> DisplayLayout {
        DisplayLayout {
            display_len: self.display_len,
            hidden_run_count: self.hidden.run_count(),
            expanded_run_count: self.expanded.len() as u64,
            layout_revision: self.layout_revision,
        }
    }

    pub fn hidden_run_index(&self) -> &HiddenRunIndex {
        &self.hidden
    }

    pub fn is_expanded(&self, run_start: u64) -> bool {
        self.expanded.contains(&run_start)
    }

    /// 已展开隐藏段（按起点升序）；只遍历用户显式展开的段，不物化全部隐藏段。
    pub fn expanded_runs(&self) -> Vec<HiddenRun> {
        self.expanded
            .iter()
            .filter_map(|&start| self.hidden.run_starting_at(start))
            .collect()
    }

    /// 折叠全部已展开隐藏段；返回是否实际改变了布局。
    pub fn collapse_all(&mut self) -> bool {
        if self.expanded.is_empty() {
            return false;
        }
        self.expanded.clear();
        self.rebuild_contributions();
        self.layout_revision = self.layout_revision.wrapping_add(1);
        true
    }

    pub fn display_len(&self) -> u64 {
        self.display_len
    }

    fn rebuild_contributions(&mut self) {
        let mut blocks: Vec<(HiddenRun, bool)> = Vec::new();
        if let Some(leading) = self.hidden.run_starting_at(0) {
            let expanded = self.expanded.contains(&0);
            blocks.push((leading, !expanded));
        }
        for &start in &self.expanded {
            if start == 0 {
                continue;
            }
            if let Some(run) = self.hidden.run_starting_at(start) {
                blocks.push((run, false));
            }
        }
        blocks.sort_by_key(|(run, _)| run.start);
        let mut contributions = Vec::with_capacity(blocks.len());
        let mut cumulative_rows = 0u64;
        for (run, placeholder) in blocks {
            let rows = if placeholder { 1 } else { run.len() };
            let rank_before = match &self.visible {
                Some(bitmap) => bitmap.rank_lt(run.start),
                None => run.start,
            };
            let display_start = rank_before.saturating_add(cumulative_rows);
            contributions.push(Contribution {
                run,
                placeholder,
                rows,
                display_start,
                rows_before: cumulative_rows,
            });
            cumulative_rows = cumulative_rows.saturating_add(rows);
        }
        self.contributions = contributions;
        self.display_len = self.visible_len.saturating_add(cumulative_rows);
    }

    fn validate_run_start(&self, run_start: u64) -> Result<HiddenRun, CoreError> {
        self.hidden.run_starting_at(run_start).ok_or_else(|| {
            CoreError::InvalidData(format!(
                "physical line {run_start} is not a hidden run start"
            ))
        })
    }

    /// 设置隐藏段展开状态；返回是否实际改变了布局。相同状态幂等返回 false。
    pub fn set_expanded(&mut self, run_start: u64, expanded: bool) -> Result<bool, CoreError> {
        self.validate_run_start(run_start)?;
        let currently = self.expanded.contains(&run_start);
        if currently == expanded {
            return Ok(false);
        }
        if expanded {
            self.expanded.insert(run_start);
        } else {
            self.expanded.remove(&run_start);
        }
        self.rebuild_contributions();
        self.layout_revision = self.layout_revision.wrapping_add(1);
        Ok(true)
    }

    fn visible_is_set(&self, physical: u64) -> bool {
        match &self.visible {
            Some(bitmap) => bitmap.contains(physical),
            None => physical < self.universe,
        }
    }

    fn display_index_of_visible(&self, physical: u64) -> Option<u64> {
        if !self.visible_is_set(physical) {
            return None;
        }
        let visual_rank = match &self.visible {
            Some(bitmap) => bitmap.rank_lt(physical),
            None => physical,
        };
        let started = self
            .contributions
            .partition_point(|c| c.run.start < physical);
        let extra_rows = if started == 0 {
            0
        } else {
            let last = &self.contributions[started - 1];
            last.rows_before.saturating_add(last.rows)
        };
        visual_rank.checked_add(extra_rows)
    }

    /// 当前显示布局下物理行对应的显示行索引；不可见的折叠行返回 None。
    pub fn display_index_of(&self, physical: u64) -> Option<u64> {
        if physical >= self.universe {
            return None;
        }
        if self.visible_is_set(physical) {
            return self.display_index_of_visible(physical);
        }
        let run = self.hidden.run_containing(physical)?;
        if !self.expanded.contains(&run.start) {
            return None;
        }
        let index = self
            .contributions
            .binary_search_by_key(&run.start, |c| c.run.start)
            .ok()?;
        let contribution = self.contributions.get(index)?;
        if contribution.placeholder {
            return None;
        }
        contribution
            .display_start
            .checked_add(physical.checked_sub(run.start)?)
    }

    /// 自动展开包含目标物理行的隐藏段（如需），返回定位结果。
    pub fn reveal_physical(&mut self, physical: u64) -> Option<RevealOutcome> {
        if physical >= self.universe {
            return None;
        }
        if self.visible_is_set(physical) {
            return self
                .display_index_of_visible(physical)
                .map(|display_index| RevealOutcome {
                    display_index,
                    changed: false,
                });
        }
        let run = self.hidden.run_containing(physical)?;
        let mut changed = false;
        if !self.expanded.contains(&run.start) {
            self.expanded.insert(run.start);
            self.rebuild_contributions();
            self.layout_revision = self.layout_revision.wrapping_add(1);
            changed = true;
        }
        let index = self
            .contributions
            .binary_search_by_key(&run.start, |c| c.run.start)
            .ok()?;
        let contribution = self.contributions.get(index)?;
        let display_index = contribution
            .display_start
            .checked_add(physical.checked_sub(run.start)?)?;
        Some(RevealOutcome {
            display_index,
            changed,
        })
    }

    /// 返回指定显示行索引对应的逻辑行描述。
    pub fn row_at(&self, display_index: u64) -> Option<DisplayRow> {
        if display_index >= self.display_len {
            return None;
        }
        let covering = self
            .contributions
            .partition_point(|c| c.display_start <= display_index);
        if covering > 0 {
            let contribution = &self.contributions[covering - 1];
            if display_index < contribution.display_start + contribution.rows {
                if contribution.placeholder {
                    return Some(DisplayRow::Placeholder {
                        run_start: contribution.run.start,
                        run_len: contribution.run.len(),
                    });
                }
                let offset = display_index - contribution.display_start;
                let physical = contribution.run.start.checked_add(offset)?;
                let fold = if contribution.run.start == 0 && offset == 0 {
                    Some(FoldControl {
                        run_start: 0,
                        run_len: contribution.run.len(),
                        expanded: true,
                    })
                } else {
                    None
                };
                return Some(DisplayRow::Line {
                    physical,
                    visual_index: None,
                    hidden: true,
                    fold,
                });
            }
        }
        let ended = self
            .contributions
            .partition_point(|c| c.display_start + c.rows <= display_index);
        let extra_rows = if ended == 0 {
            0
        } else {
            let last = &self.contributions[ended - 1];
            last.rows_before.saturating_add(last.rows)
        };
        let visual_rank = display_index.checked_sub(extra_rows)?;
        if visual_rank >= self.visible_len {
            return None;
        }
        let physical = match &self.visible {
            Some(bitmap) => bitmap.select(visual_rank)?,
            None => visual_rank,
        };
        let fold = self
            .hidden
            .run_after_visible(physical)
            .map(|run| FoldControl {
                run_start: run.start,
                run_len: run.len(),
                expanded: self.expanded.contains(&run.start),
            });
        Some(DisplayRow::Line {
            physical,
            visual_index: Some(visual_rank),
            hidden: false,
            fold,
        })
    }

    pub fn row_window(&self, start: u64, count: usize) -> Vec<DisplayRow> {
        if count == 0 || start >= self.display_len {
            return Vec::new();
        }
        let end = start.saturating_add(count as u64).min(self.display_len);
        let mut rows = Vec::with_capacity((end - start) as usize);
        for display_index in start..end {
            if let Some(row) = self.row_at(display_index) {
                rows.push(row);
            }
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::PlanResult;

    fn plan_with_visible(universe: u64, visible_indices: Vec<u64>) -> PlanResult {
        let bitmap = crate::bitmap::LineBitmap::from_sorted_indices(universe, visible_indices);
        PlanResult::from_parts(
            universe,
            Some(bitmap),
            crate::bitmap::LineBitmap::empty(universe),
            None,
        )
    }

    fn plan_all_visible(universe: u64) -> PlanResult {
        PlanResult::all_visible(universe)
    }

    fn lcg(state: &mut u64) -> u64 {
        *state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        *state >> 11
    }

    fn reference_hidden_runs(visible: &LineBitmap, universe: u64) -> Vec<HiddenRun> {
        let mut runs = Vec::new();
        let mut line = 0u64;
        while line < universe {
            if visible.contains(line) {
                line += 1;
            } else {
                let start = line;
                while line < universe && !visible.contains(line) {
                    line += 1;
                }
                runs.push(HiddenRun { start, end: line });
            }
        }
        runs
    }

    fn naive_rows(
        universe: u64,
        visible: Option<&LineBitmap>,
        expanded: &std::collections::BTreeSet<u64>,
    ) -> Vec<DisplayRow> {
        let mut rows = Vec::new();
        let is_visible = |line: u64| match visible {
            Some(bitmap) => bitmap.contains(line),
            None => true,
        };
        let mut line = 0u64;
        while line < universe {
            if is_visible(line) {
                let visual = match visible {
                    Some(bitmap) => bitmap.rank_lt(line),
                    None => line,
                };
                let fold = if line + 1 < universe && !is_visible(line + 1) {
                    let mut end = line + 1;
                    while end < universe && !is_visible(end) {
                        end += 1;
                    }
                    let run_start = line + 1;
                    Some(FoldControl {
                        run_start,
                        run_len: end - run_start,
                        expanded: expanded.contains(&run_start),
                    })
                } else {
                    None
                };
                rows.push(DisplayRow::Line {
                    physical: line,
                    visual_index: Some(visual),
                    hidden: false,
                    fold,
                });
                line += 1;
            } else {
                let start = line;
                while line < universe && !is_visible(line) {
                    line += 1;
                }
                let run = HiddenRun { start, end: line };
                let is_expanded = expanded.contains(&run.start);
                if start == 0 && !is_expanded {
                    rows.push(DisplayRow::Placeholder {
                        run_start: run.start,
                        run_len: run.len(),
                    });
                } else if is_expanded {
                    for physical in run.start..run.end {
                        let fold = if run.start == 0 && physical == run.start {
                            Some(FoldControl {
                                run_start: run.start,
                                run_len: run.len(),
                                expanded: true,
                            })
                        } else {
                            None
                        };
                        rows.push(DisplayRow::Line {
                            physical,
                            visual_index: None,
                            hidden: true,
                            fold,
                        });
                    }
                }
            }
        }
        rows
    }

    #[test]
    fn collapsed_layout_and_leading_placeholder() {
        let plan = plan_with_visible(20, vec![3, 4, 8, 19]);
        let state = DisplayState::new(&plan);
        let layout = state.layout();
        assert_eq!(layout.hidden_run_count, 3);
        assert_eq!(layout.expanded_run_count, 0);
        assert_eq!(layout.display_len, 5);
        assert_eq!(
            state.row_window(0, 10),
            vec![
                DisplayRow::Placeholder {
                    run_start: 0,
                    run_len: 3
                },
                DisplayRow::Line {
                    physical: 3,
                    visual_index: Some(0),
                    hidden: false,
                    fold: None
                },
                DisplayRow::Line {
                    physical: 4,
                    visual_index: Some(1),
                    hidden: false,
                    fold: Some(FoldControl {
                        run_start: 5,
                        run_len: 3,
                        expanded: false
                    }),
                },
                DisplayRow::Line {
                    physical: 8,
                    visual_index: Some(2),
                    hidden: false,
                    fold: Some(FoldControl {
                        run_start: 9,
                        run_len: 10,
                        expanded: false
                    }),
                },
                DisplayRow::Line {
                    physical: 19,
                    visual_index: Some(3),
                    hidden: false,
                    fold: None
                },
            ]
        );
        assert_eq!(state.row_at(5), None);
        assert_eq!(state.row_window(100, 5), Vec::new());
    }

    #[test]
    fn expanding_nonleading_run_inserts_context_after_anchor() {
        let plan = plan_with_visible(20, vec![3, 4, 8, 19]);
        let mut state = DisplayState::new(&plan);
        let initial_revision = state.layout().layout_revision;
        assert!(state.set_expanded(5, true).unwrap());
        assert_eq!(state.layout().layout_revision, initial_revision + 1);
        assert_eq!(state.layout().display_len, 8);
        assert_eq!(state.layout().expanded_run_count, 1);
        let rows = state.row_window(0, 20);
        assert_eq!(rows.len(), 8);
        assert_eq!(
            rows[2],
            DisplayRow::Line {
                physical: 4,
                visual_index: Some(1),
                hidden: false,
                fold: Some(FoldControl {
                    run_start: 5,
                    run_len: 3,
                    expanded: true
                }),
            }
        );
        assert_eq!(
            rows[3..6],
            [
                DisplayRow::Line {
                    physical: 5,
                    visual_index: None,
                    hidden: true,
                    fold: None
                },
                DisplayRow::Line {
                    physical: 6,
                    visual_index: None,
                    hidden: true,
                    fold: None
                },
                DisplayRow::Line {
                    physical: 7,
                    visual_index: None,
                    hidden: true,
                    fold: None
                },
            ]
        );
        assert_eq!(rows[6].physical(), Some(8));
        // 幂等设置不改变布局修订号
        let rev = state.layout().layout_revision;
        assert!(!state.set_expanded(5, true).unwrap());
        assert_eq!(state.layout().layout_revision, rev);
        // 折叠恢复
        assert!(state.set_expanded(5, false).unwrap());
        assert_eq!(state.layout().display_len, 5);
        assert!(state.set_expanded(5, false).unwrap() == false);
    }

    #[test]
    fn collapse_all_clears_expanded_runs_and_restores_layout() {
        let plan = plan_with_visible(12, vec![2, 7]);
        let mut state = DisplayState::new(&plan);
        // 无展开段时幂等且不递增修订号
        let rev0 = state.layout().layout_revision;
        assert!(!state.collapse_all());
        assert_eq!(state.layout().layout_revision, rev0);

        // 前导段 + 非前导段均展开
        assert!(state.set_expanded(0, true).unwrap());
        assert!(state.set_expanded(3, true).unwrap());
        assert!(state.set_expanded(8, true).unwrap());
        assert_eq!(state.layout().expanded_run_count, 3);
        assert_eq!(state.expanded_runs().len(), 3);
        assert_eq!(state.expanded_runs()[0].start, 0);
        let rev_expanded = state.layout().layout_revision;
        let display_expanded = state.layout().display_len;

        assert!(state.collapse_all());
        let layout = state.layout();
        assert_eq!(layout.expanded_run_count, 0);
        assert!(state.expanded_runs().is_empty());
        assert_eq!(layout.layout_revision, rev_expanded + 1);
        assert!(layout.display_len < display_expanded);
        // 前导隐藏段恢复占位，非前导隐藏段恢复折叠锚点
        assert_eq!(
            state.row_at(0),
            Some(DisplayRow::Placeholder {
                run_start: 0,
                run_len: 2
            })
        );
        assert!(matches!(
            state.row_at(1),
            Some(DisplayRow::Line {
                physical: 2,
                visual_index: Some(0),
                hidden: false,
                fold: Some(FoldControl {
                    run_start: 3,
                    run_len: 4,
                    expanded: false
                }),
            })
        ));
        // 再次全部折叠幂等
        assert!(!state.collapse_all());
        assert_eq!(state.layout().layout_revision, layout.layout_revision);
    }

    #[test]
    fn leading_run_expands_in_place_with_collapse_control_on_first_row() {
        let plan = plan_with_visible(4, vec![]);
        let mut state = DisplayState::new(&plan);
        assert_eq!(state.layout().hidden_run_count, 1);
        assert_eq!(
            state.row_window(0, 5),
            vec![DisplayRow::Placeholder {
                run_start: 0,
                run_len: 4
            }]
        );
        assert!(state.set_expanded(0, true).unwrap());
        assert_eq!(state.layout().display_len, 4);
        let rows = state.row_window(0, 4);
        assert_eq!(
            rows[0],
            DisplayRow::Line {
                physical: 0,
                visual_index: None,
                hidden: true,
                fold: Some(FoldControl {
                    run_start: 0,
                    run_len: 4,
                    expanded: true
                }),
            }
        );
        assert!(rows[1..].iter().all(|row| matches!(
            row,
            DisplayRow::Line {
                hidden: true,
                fold: None,
                ..
            }
        )));
        assert!(state.set_expanded(0, false).unwrap());
        assert_eq!(
            state.row_window(0, 1),
            vec![DisplayRow::Placeholder {
                run_start: 0,
                run_len: 4
            }]
        );
    }

    #[test]
    fn invalid_run_start_returns_error_and_keeps_layout() {
        let plan = plan_with_visible(10, vec![0, 2, 5]);
        let mut state = DisplayState::new(&plan);
        let before = state.layout();
        // 2 是可见行，4 是隐藏段 [3,5) 内部而非起点
        for invalid in [2, 4, 999] {
            let err = state.set_expanded(invalid, true).unwrap_err();
            assert!(matches!(err, crate::source::CoreError::InvalidData(_)));
            assert_eq!(state.layout(), before);
        }
    }

    #[test]
    fn all_visible_has_no_hidden_runs_and_identity_rows() {
        for plan in [
            plan_all_visible(10),
            plan_with_visible(10, (0..10).collect()),
        ] {
            let state = DisplayState::new(&plan);
            assert_eq!(state.layout().hidden_run_count, 0);
            assert_eq!(state.layout().display_len, 10);
            assert_eq!(
                state.row_window(0, 10)[2],
                DisplayRow::Line {
                    physical: 2,
                    visual_index: Some(2),
                    hidden: false,
                    fold: None,
                }
            );
            assert_eq!(state.row_at(10), None);
        }
        let empty = DisplayState::new(&plan_all_visible(0));
        assert_eq!(empty.layout().display_len, 0);
        assert_eq!(empty.layout().hidden_run_count, 0);
        assert_eq!(empty.row_window(0, 5), Vec::new());
    }

    #[test]
    fn reveal_physical_expands_target_and_returns_display_index() {
        let plan = plan_with_visible(12, vec![0, 5, 10]);
        let mut state = DisplayState::new(&plan);
        let outcome = state.reveal_physical(7).unwrap();
        assert!(outcome.changed);
        assert_eq!(outcome.display_index, 3);
        assert_eq!(state.layout().expanded_run_count, 1);
        assert_eq!(
            state.row_at(3),
            Some(DisplayRow::Line {
                physical: 7,
                visual_index: None,
                hidden: true,
                fold: None,
            })
        );
        // 已展开再次定位不改变布局
        let rev = state.layout().layout_revision;
        let again = state.reveal_physical(7).unwrap();
        assert!(!again.changed);
        assert_eq!(again.display_index, 3);
        assert_eq!(state.layout().layout_revision, rev);
        // 可见行无需展开
        let visible = state.reveal_physical(5).unwrap();
        assert!(!visible.changed);
        assert_eq!(visible.display_index, 1);
        let first = state.reveal_physical(0).unwrap();
        assert_eq!(first.display_index, 0);
        assert!(state.reveal_physical(12).is_none());

        // 前导隐藏段自动展开
        let mut leading = DisplayState::new(&plan_with_visible(12, vec![5, 10]));
        let outcome = leading.reveal_physical(2).unwrap();
        assert!(outcome.changed);
        assert_eq!(outcome.display_index, 2);
        assert_eq!(leading.layout().display_len, 7);
        assert_eq!(
            leading.row_at(0),
            Some(DisplayRow::Line {
                physical: 0,
                visual_index: None,
                hidden: true,
                fold: Some(FoldControl {
                    run_start: 0,
                    run_len: 5,
                    expanded: true
                }),
            })
        );
        assert_eq!(leading.display_index_of(2), Some(2));
        assert_eq!(leading.display_index_of(1), Some(1));
        assert_eq!(leading.display_index_of(5), Some(5));
        assert_eq!(leading.display_index_of(10), Some(6));
        // 未展开的尾部隐藏段（物理行 11）不占显示行
        assert_eq!(leading.display_index_of(11), None);
    }

    #[test]
    fn reset_for_plan_with_same_visible_preserves_expansion_and_revision() {
        let mut state = DisplayState::new(&plan_with_visible(10, vec![0, 4, 8]));
        state.set_expanded(1, true).unwrap();
        let expanded = state.layout();
        // 新 Arc 但可见集合内容相同（仅搜索匹配/装饰变化）：保留展开状态、修订号与显示行
        let same_visible = plan_with_visible(10, vec![0, 4, 8]);
        state.reset_for_plan(&same_visible);
        assert_eq!(state.layout(), expanded);
        assert_eq!(state.layout().expanded_run_count, 1);
        assert_eq!(state.row_window(0, 4)[1].physical(), Some(1));
        // 可见集合实际变化时才重置
        state.reset_for_plan(&plan_with_visible(10, vec![0, 2, 4, 6, 8]));
        assert_eq!(state.layout().expanded_run_count, 0);
        assert!(state.layout().layout_revision > expanded.layout_revision);
    }

    #[test]
    fn reset_for_plan_clears_expansion_and_bumps_revision() {
        let mut state = DisplayState::new(&plan_with_visible(10, vec![0, 4, 8]));
        let before = state.layout();
        state.set_expanded(1, true).unwrap();
        state.set_expanded(5, true).unwrap();
        let expanded = state.layout();
        assert_eq!(expanded.expanded_run_count, 2);
        assert!(expanded.layout_revision > before.layout_revision);
        state.reset_for_plan(&plan_with_visible(10, vec![0, 2, 4, 6, 8]));
        let after = state.layout();
        assert_eq!(after.expanded_run_count, 0);
        assert_eq!(after.hidden_run_count, 5);
        assert!(after.layout_revision > expanded.layout_revision);
        assert_eq!(
            state.row_window(0, 1)[0],
            DisplayRow::Line {
                physical: 0,
                visual_index: Some(0),
                hidden: false,
                fold: Some(FoldControl {
                    run_start: 1,
                    run_len: 1,
                    expanded: false
                }),
            }
        );
    }

    #[test]
    fn matches_naive_reference_across_random_patterns_and_expansions() {
        for &universe in &[0u64, 1, 2, 7, 63, 64, 65, 300, 1000] {
            for &density in &[0u64, 1, 5, 20, 50, 90, 100] {
                let mut seed = universe.wrapping_mul(113) + density * 7 + 1;
                let visible_indices: Vec<u64> = (0..universe)
                    .filter(|_| lcg(&mut seed) % 100 < density)
                    .collect();
                let plan = plan_with_visible(universe, visible_indices);
                let mut state = DisplayState::new(&plan);
                let visible_bitmap = plan.visible.as_deref();
                let runs = match visible_bitmap {
                    Some(bitmap) => reference_hidden_runs(bitmap, universe),
                    None => Vec::new(),
                };
                assert_eq!(state.layout().hidden_run_count, runs.len() as u64);
                let mut expanded = std::collections::BTreeSet::new();
                let mut expected = naive_rows(universe, visible_bitmap, &expanded);
                assert_eq!(state.layout().display_len, expected.len() as u64);
                assert_eq!(state.row_window(0, expected.len() + 5), expected);

                for (index, run) in runs.iter().enumerate() {
                    if (index + density as usize) % 3 != 0 && runs.len() > 3 {
                        continue;
                    }
                    assert!(state.set_expanded(run.start, true).unwrap());
                    expanded.insert(run.start);
                    expected = naive_rows(universe, visible_bitmap, &expanded);
                    assert_eq!(
                        state.layout().display_len,
                        expected.len() as u64,
                        "u={universe} d={density} expand={}",
                        run.start
                    );
                    let start = expected.len().saturating_sub(9) / 2;
                    assert_eq!(
                        state.row_window(start as u64, 17),
                        expected[start..(start + 17).min(expected.len())].to_vec(),
                        "u={universe} d={density} window"
                    );
                }
                // 逆序折叠已展开的部分段并与参考一致
                let to_collapse: Vec<u64> = expanded.iter().rev().take(3).copied().collect();
                for run_start in to_collapse {
                    let changed = state.set_expanded(run_start, false).unwrap();
                    assert!(changed);
                    expanded.remove(&run_start);
                    expected = naive_rows(universe, visible_bitmap, &expanded);
                    assert_eq!(state.row_window(0, expected.len()), expected);
                }
            }
        }
    }

    #[test]
    fn large_universe_crosses_multiple_zero_run_blocks() {
        let universe = 100_000u64;
        // 每 4 行保留 1 行（第 0、4、8... 行可见），跨越多个 4096 行块
        let visible: Vec<u64> = (0..universe).step_by(4).collect();
        let plan = plan_with_visible(universe, visible.clone());
        let mut state = DisplayState::new(&plan);
        assert_eq!(state.layout().hidden_run_count, 25_000);
        assert_eq!(state.layout().display_len, 25_000);
        let rows = state.row_window(0, 4);
        assert_eq!(
            rows[0],
            DisplayRow::Line {
                physical: 0,
                visual_index: Some(0),
                hidden: false,
                fold: Some(FoldControl {
                    run_start: 1,
                    run_len: 3,
                    expanded: false
                }),
            }
        );
        assert_eq!(rows[1].physical(), Some(4));
        // 跨越块边界的折叠锚点仍正确
        let near_block = state.row_window(1022, 4);
        assert_eq!(near_block[0].physical(), Some(4088));
        assert_eq!(near_block[1].physical(), Some(4092));
        let outcome = state.reveal_physical(999_999);
        assert!(outcome.is_none());
        let target = state.reveal_physical(65_539).unwrap();
        assert!(target.changed);
        assert_eq!(
            state.row_at(target.display_index),
            Some(DisplayRow::Line {
                physical: 65_539,
                visual_index: None,
                hidden: true,
                fold: None,
            })
        );
    }

    impl DisplayRow {
        fn physical(&self) -> Option<u64> {
            match self {
                DisplayRow::Line { physical, .. } => Some(*physical),
                DisplayRow::Placeholder { .. } => None,
            }
        }
    }
}
