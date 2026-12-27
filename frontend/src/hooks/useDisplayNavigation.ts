import { useCallback, useRef, type Dispatch, type SetStateAction } from 'react';
import {
  collapseAllHiddenRuns as collapseAllHiddenRunsRequest,
  revealPhysicalLine,
  setHiddenRunExpanded,
} from '../bridge_client';
import type { DisplayLayout } from '../generated/rpc';
import type { FileData } from './useFileManagement';
import { applyDisplayLayoutToFiles } from '../utils/displayLayout';

export interface UseDisplayNavigationOptions {
  activeFileId: string | null;
  setFiles: Dispatch<SetStateAction<FileData[]>>;
  highlightedPhysical: number | null;
  findNextSearchMatch: (direction: 'next' | 'prev', fromPhysical: number | null) => Promise<number>;
  handleJumpToLine: (index: number, totalLines: number, physicalIndex?: number | null) => void;
  handleJumpToBookmark: (
    lineIndex: number,
    onJump: (displayIndex: number, layout: DisplayLayout, physicalIndex: number) => void,
  ) => void | Promise<void>;
  setHighlightedIndex: (index: number | null) => void;
  setHighlightedPhysical: (index: number | null) => void;
  /** 布局应用后同步有效搜索匹配数等派生状态 */
  onDisplayLayoutApplied?: (fileId: string, layout: DisplayLayout) => void;
}

/**
 * 折叠显示布局与物理行导航编排：
 * - 将宿主返回的显示布局单调同步到文件列表；
 * - 跳转隐藏物理行前原子展开所在段，再定位并高亮真实行；
 * - 统一管理当前激活文件引用与异步导航请求新鲜度。
 */
export function useDisplayNavigation({
  activeFileId,
  setFiles,
  highlightedPhysical,
  findNextSearchMatch,
  handleJumpToLine,
  handleJumpToBookmark,
  setHighlightedIndex,
  setHighlightedPhysical,
  onDisplayLayoutApplied,
}: UseDisplayNavigationOptions) {
  // 异步导航/布局回调使用的最新激活文件引用（render 时同步，避免 setTimeout/await 捕获旧值）
  const activeFileIdLiveRef = useRef<string | null>(activeFileId);
  activeFileIdLiveRef.current = activeFileId;
  const jumpRequestSeqRef = useRef(0);

  // 应用宿主返回的显示布局元数据（仅在修订号不倒退时更新）
  const applyDisplayLayout = useCallback(
    (fileId: string, layout: DisplayLayout) => {
      setFiles((prev) => applyDisplayLayoutToFiles(prev, fileId, layout));
      onDisplayLayoutApplied?.(fileId, layout);
    },
    [setFiles, onDisplayLayoutApplied],
  );

  // 展开隐藏物理行：宿主原子展开所在段并返回显示行索引，再定位高亮真实行
  const revealPhysicalAndJump = useCallback(
    async (fileId: string, physicalIndex: number): Promise<boolean> => {
      if (!fileId || physicalIndex < 0) return false;
      const requestSeq = ++jumpRequestSeqRef.current;
      const revealed = await revealPhysicalLine(fileId, physicalIndex);
      if (!revealed) return false;
      applyDisplayLayout(fileId, revealed.layout);
      if (revealed.displayIndex < 0) return false;
      if (activeFileIdLiveRef.current !== fileId || requestSeq !== jumpRequestSeqRef.current) {
        return false;
      }
      handleJumpToLine(revealed.displayIndex, revealed.layout.displayLen, physicalIndex);
      return true;
    },
    [applyDisplayLayout, handleJumpToLine],
  );

  const toggleHiddenRun = useCallback(
    async (runStart: number, expanded: boolean) => {
      const fileId = activeFileIdLiveRef.current;
      if (!fileId) return;
      const layout = await setHiddenRunExpanded(fileId, runStart, expanded);
      if (layout) applyDisplayLayout(fileId, layout);
    },
    [applyDisplayLayout],
  );

  const collapseAllHiddenRuns = useCallback(async () => {
    const fileId = activeFileIdLiveRef.current;
    if (!fileId) return;
    const layout = await collapseAllHiddenRunsRequest(fileId);
    if (layout) applyDisplayLayout(fileId, layout);
  }, [applyDisplayLayout]);

  const findNextSearchMatchWithJump = useCallback(
    async (direction: 'next' | 'prev') => {
      const fileId = activeFileId;
      if (!fileId) return;
      const nextPhysical = await findNextSearchMatch(direction, highlightedPhysical);
      if (nextPhysical === -1) return;
      if (activeFileIdLiveRef.current !== fileId) return;
      await revealPhysicalAndJump(fileId, nextPhysical);
    },
    [activeFileId, findNextSearchMatch, highlightedPhysical, revealPhysicalAndJump],
  );

  const jumpToPhysical = useCallback(
    (physicalIndex: number) => {
      const fileId = activeFileIdLiveRef.current;
      if (fileId) void revealPhysicalAndJump(fileId, physicalIndex);
    },
    [revealPhysicalAndJump],
  );

  const jumpToLineNumber = useCallback(
    (lineNum: number) => {
      const fileId = activeFileIdLiveRef.current;
      if (fileId) void revealPhysicalAndJump(fileId, lineNum - 1);
    },
    [revealPhysicalAndJump],
  );

  const jumpToBookmarkIndex = useCallback(
    (lineIndex: number) => {
      const fileId = activeFileId;
      if (!fileId) return;
      void handleJumpToBookmark(lineIndex, (displayIndex, layout, physicalIndex) => {
        applyDisplayLayout(fileId, layout);
        if (activeFileIdLiveRef.current !== fileId) return;
        handleJumpToLine(displayIndex, layout.displayLen, physicalIndex);
      });
    },
    [activeFileId, applyDisplayLayout, handleJumpToBookmark, handleJumpToLine],
  );

  const selectLine = useCallback(
    (displayIndex: number, physicalIndex?: number) => {
      setHighlightedIndex(displayIndex);
      if (physicalIndex !== undefined) setHighlightedPhysical(physicalIndex);
    },
    [setHighlightedIndex, setHighlightedPhysical],
  );

  return {
    activeFileIdLiveRef,
    applyDisplayLayout,
    revealPhysicalAndJump,
    toggleHiddenRun,
    collapseAllHiddenRuns,
    findNextSearchMatchWithJump,
    jumpToPhysical,
    jumpToLineNumber,
    jumpToBookmarkIndex,
    selectLine,
  };
}
