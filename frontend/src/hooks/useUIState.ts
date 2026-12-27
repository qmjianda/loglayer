/**
 * useUIState - UI interaction state hook
 *
 * Manages UI state like sidebar width, active views, find/goto visibility,
 * scroll position, and keyboard shortcuts.
 */

import {
  useState,
  useCallback,
  useEffect,
  useRef,
  type Dispatch,
  type SetStateAction,
} from 'react';
import { useSearchStore } from '../store/searchStore';
import { isEditableEventTarget } from '../utils/keyboard';

export type SidebarView = 'main' | 'search' | 'workspace';
export type ActiveView = SidebarView | 'help';

export interface UseUIStateProps {
  undo: () => void;
  redo: () => void;
  setSearchQuery: (query: string) => void;
  searchQuery: string;
  canvasSelectedText?: string;
  // 书签导航回调
  onNavigateToNextBookmark?: () => void;
  onNavigateToPrevBookmark?: () => void;
  // 快捷键回调
  onToggleSidebar?: () => void;
  onOpenFile?: () => void;
  onOpenFolder?: () => void;
  onShowSearchHistory?: () => void;
  /** Esc 两段式第二段：查找条已收起且搜索词非空时清空搜索（VSCode 语义） */
  onClearSearch?: () => void;
}

export interface UseUIStateReturn {
  // View state
  activeView: ActiveView;
  setActiveView: (view: ActiveView) => void;
  /** 侧栏实际渲染的视图；activeView 为 help 时保留上一次非帮助视图 */
  sidebarView: SidebarView;

  // Sidebar
  sidebarWidth: number;
  setSidebarWidth: Dispatch<SetStateAction<number>>;

  // Inspector (右侧操作台)
  inspectorWidth: number;
  setInspectorWidth: Dispatch<SetStateAction<number>>;

  // Find/GoTo widgets
  isGoToLineVisible: boolean;
  setIsGoToLineVisible: (visible: boolean) => void;
  goToLineFocusRequest: number;

  // Scroll/highlight
  scrollToIndex: number | null;
  setScrollToIndex: (index: number | null) => void;
  /** 当前高亮行在显示行坐标中的索引（滚动/高亮渲染用） */
  highlightedIndex: number | null;
  setHighlightedIndex: (index: number | null) => void;
  /** 当前高亮行对应的原始物理行号（状态栏/搜索/书签导航基准） */
  highlightedPhysical: number | null;
  setHighlightedPhysical: (index: number | null) => void;

  // Processing status
  isProcessing: boolean;
  setIsProcessing: (processing: boolean) => void;
  loadingProgress: number;
  setLoadingProgress: (progress: number) => void;
  operationStatus: { op: string; progress: number; error?: string } | null;
  setOperationStatus: (status: { op: string; progress: number; error?: string } | null) => void;

  // Workspace
  workspaceRoot: { path: string; name: string } | null;
  setWorkspaceRoot: (root: { path: string; name: string } | null) => void;

  // Jump to line helper（display index + display total；可选物理行号）
  handleJumpToLine: (index: number, totalLines: number, physicalIndex?: number | null) => void;

  // Log viewer interaction handler
  handleLogViewerInteraction: () => void;

  // File watch
  isWatching: boolean;
  setIsWatching: (watching: boolean) => void;
  hasNewContent: boolean;
  setHasNewContent: (has: boolean) => void;
}

export function useUIState({
  undo,
  redo,
  setSearchQuery,
  searchQuery,
  canvasSelectedText,
  onNavigateToNextBookmark,
  onNavigateToPrevBookmark,
  onToggleSidebar,
  onOpenFile,
  onOpenFolder,
  onShowSearchHistory,
  onClearSearch,
}: UseUIStateProps): UseUIStateReturn {
  // View state
  const [activeView, setActiveView] = useState<ActiveView>('main');
  const [lastSidebarView, setLastSidebarView] = useState<SidebarView>('main');

  useEffect(() => {
    if (activeView !== 'help') setLastSidebarView(activeView);
  }, [activeView]);

  const sidebarView: SidebarView = activeView === 'help' ? lastSidebarView : activeView;

  // Sidebar
  const [sidebarWidth, setSidebarWidth] = useState(288);

  // Inspector (右侧操作台)
  const [inspectorWidth, setInspectorWidth] = useState(300);

  // GoTo widget（find widget 可见性由 searchStore per-tab 管理）
  const [isGoToLineVisible, setIsGoToLineVisible] = useState(false);
  // Ctrl+G 幂等守卫：widget 已打开时递增计数让既有输入框重新聚焦，不新建实例
  const [goToLineFocusRequest, setGoToLineFocusRequest] = useState(0);

  // Scroll/highlight
  const [scrollToIndex, setScrollToIndex] = useState<number | null>(null);
  const [highlightedIndex, setHighlightedIndex] = useState<number | null>(null);
  const [highlightedPhysical, setHighlightedPhysical] = useState<number | null>(null);

  // Processing status
  const [isProcessing, setIsProcessing] = useState(false);
  const [loadingProgress, setLoadingProgress] = useState(0);
  const [operationStatus, setOperationStatus] = useState<{
    op: string;
    progress: number;
    error?: string;
  } | null>(null);

  // Workspace
  const [workspaceRoot, setWorkspaceRoot] = useState<{ path: string; name: string } | null>(null);

  // File watch
  const [isWatching, setIsWatching] = useState(false);
  const [hasNewContent, setHasNewContent] = useState(false);

  // Keyboard shortcuts
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      // 已被局部处理器消费的事件（preventDefault）不再触发全局快捷键
      if (e.defaultPrevented) return;
      const isInput = isEditableEventTarget(e.target);

      const isZ = e.key.toLowerCase() === 'z';
      const isY = e.key.toLowerCase() === 'y';
      const isF = e.key.toLowerCase() === 'f';
      const isG = e.key.toLowerCase() === 'g';
      const isB = e.key.toLowerCase() === 'b';
      const isO = e.key.toLowerCase() === 'o';
      const isH = e.key.toLowerCase() === 'h';
      const isCmdOrCtrl = e.metaKey || e.ctrlKey;
      const isShift = e.shiftKey;

      // Ctrl+B: 切换侧边栏
      if (isCmdOrCtrl && isB && !isInput) {
        e.preventDefault();
        onToggleSidebar?.();
        return;
      }

      // Ctrl+O: 打开文件
      if (isCmdOrCtrl && isO && !isShift && !isInput) {
        e.preventDefault();
        onOpenFile?.();
        return;
      }

      // Ctrl+Shift+O: 打开文件夹
      if (isCmdOrCtrl && isO && isShift && !isInput) {
        e.preventDefault();
        onOpenFolder?.();
        return;
      }

      // Ctrl+H: 搜索历史（Ctrl+Shift+H 让位给"高亮选中文本"）
      if (isCmdOrCtrl && isH && !isShift && !isInput) {
        e.preventDefault();
        onShowSearchHistory?.();
        return;
      }

      if (isCmdOrCtrl && isZ && !isInput) {
        e.preventDefault();
        if (isShift) redo();
        else undo();
      } else if (isCmdOrCtrl && isY && !isInput) {
        e.preventDefault();
        redo();
      } else if (isCmdOrCtrl && isF) {
        // 注意：Ctrl+F 有意不受 isInput 守卫限制——任何焦点位置（含其他输入框）
        // 按下都应打开/聚焦 find widget，与其他快捷键的不对称是设计行为
        e.preventDefault();
        const selText = canvasSelectedText || window.getSelection()?.toString() || '';
        if (selText) {
          const firstLine = selText.split(/\r?\n/)[0].trim();
          if (firstLine) {
            setSearchQuery(firstLine);
          }
        }
        // 打开激活面板的 find widget 并触发 focus+select（无激活面板 no-op）
        const activePanelId = useSearchStore.getState().activePanelId;
        if (activePanelId) {
          useSearchStore.getState().requestFocus(activePanelId);
        }
      } else if (isCmdOrCtrl && isG && !isInput) {
        e.preventDefault();
        if (isGoToLineVisible) {
          setGoToLineFocusRequest((n) => n + 1);
        } else {
          setIsGoToLineVisible(true);
        }
      } else if (e.key === 'F2' && !isInput) {
        e.preventDefault();
        if (isShift) {
          onNavigateToPrevBookmark?.();
        } else {
          onNavigateToNextBookmark?.();
        }
      } else if (e.key === 'Escape') {
        // 两段式：作用于激活面板的 find widget
        const activePanelId = useSearchStore.getState().activePanelId;
        const activeTab = activePanelId ? useSearchStore.getState().tabs[activePanelId] : undefined;
        if (activePanelId && activeTab?.isFindVisible) {
          // 第一段：收起查找条，保留搜索词与高亮
          useSearchStore.getState().setFindVisible(activePanelId, false);
        } else if (searchQuery && onClearSearch) {
          // 第二段：查找条已收起且仍有搜索词时清空
          onClearSearch();
        }
        if (isGoToLineVisible) setIsGoToLineVisible(false);
      }
    };

    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [
    undo,
    redo,
    isGoToLineVisible,
    setSearchQuery,
    searchQuery,
    canvasSelectedText,
    onNavigateToNextBookmark,
    onNavigateToPrevBookmark,
    onToggleSidebar,
    onOpenFile,
    onOpenFolder,
    onShowSearchHistory,
    onClearSearch,
  ]);

  // Jump to line
  const scrollResetTimerRef = useRef<number | null>(null);
  useEffect(
    () => () => {
      if (scrollResetTimerRef.current !== null) {
        clearTimeout(scrollResetTimerRef.current);
        scrollResetTimerRef.current = null;
      }
    },
    [],
  );
  const handleJumpToLine = useCallback(
    (index: number, totalLines: number, physicalIndex?: number | null) => {
      if (totalLines === 0) return;

      const boundedIndex = Math.max(0, Math.min(index, totalLines - 1));

      setScrollToIndex(boundedIndex);
      setHighlightedIndex(boundedIndex);
      if (physicalIndex !== undefined) {
        setHighlightedPhysical(physicalIndex);
      }

      // 先清空上一跳的清空定时器，防止快速连续跳转时旧定时器清除新滚动信号
      if (scrollResetTimerRef.current !== null) {
        clearTimeout(scrollResetTimerRef.current);
      }
      scrollResetTimerRef.current = window.setTimeout(() => {
        setScrollToIndex(null);
      }, 150);
    },
    [],
  );

  // Handle log viewer interaction (clears highlight when user interacts)
  const handleLogViewerInteraction = useCallback(() => {
    if (highlightedIndex !== null) {
      setHighlightedIndex(null);
    }
    const activePanelId = useSearchStore.getState().activePanelId;
    const findVisible = activePanelId
      ? useSearchStore.getState().tabs[activePanelId]?.isFindVisible
      : false;
    if (!findVisible && activeView !== 'search' && searchQuery) {
      setSearchQuery('');
    }
  }, [highlightedIndex, activeView, searchQuery, setSearchQuery]);

  return {
    activeView,
    setActiveView,
    sidebarView,
    sidebarWidth,
    setSidebarWidth,
    inspectorWidth,
    setInspectorWidth,
    isGoToLineVisible,
    setIsGoToLineVisible,
    goToLineFocusRequest,
    scrollToIndex,
    setScrollToIndex,
    highlightedIndex,
    setHighlightedIndex,
    highlightedPhysical,
    setHighlightedPhysical,
    isProcessing,
    setIsProcessing,
    loadingProgress,
    setLoadingProgress,
    operationStatus,
    setOperationStatus,
    workspaceRoot,
    setWorkspaceRoot,
    handleJumpToLine,
    handleLogViewerInteraction,
    isWatching,
    setIsWatching,
    hasNewContent,
    setHasNewContent,
  };
}
