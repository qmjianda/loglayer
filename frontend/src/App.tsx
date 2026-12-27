/**
 * App.tsx - 应用程序主入口
 *
 * 采用了 Hook 分离架构，将复杂的业务逻辑分发到各个 custom hooks 中：
 * - useFileManagement: 处理文件打开、关闭、切换。
 * - useLayerManagement: 处理图层的增删改查、拖拽排序、撤销重做。
 * - useSearch: 处理全局搜索逻辑。
 * - useBridge: 处理前端与 Python 后端的信号监听与数据同步。
 */

import { logger } from './utils/logger';
import { applyStatsFinished } from './utils/layerStats';
import { pathsEqual } from './utils/pathIdentity';
import { gotoLineTotalLines } from './utils/lineCoordinates';
import React, { useCallback, useEffect, useMemo, useState, useRef } from 'react';
import { Columns2, Search } from 'lucide-react';
import { DockviewApi } from 'dockview-react';
import { EditorArea } from './components/EditorArea';
import { PluginWidgetSlot } from './components/PluginWidgetSlot';
import { EditorGoToLineWidget } from './components/EditorGoToLineWidget';
import { HelpPanel } from './components/HelpPanel';
import { StatusBar } from './components/StatusBar';
import { IndexingOverlay } from './components/LoadingOverlays';
import { InspectorDock } from './components/layout/InspectorDock';
import { SidebarView } from './components/layout/SidebarView';
import { AppOverlays } from './components/layout/AppOverlays';
import { FilterBar } from './components/FilterBar';
import { LayerType, LogLine, SearchConfig } from './types';
import { ProcessedCache } from './hooks/useFileManagement';
import {
  openFile,
  syncAll,
  toggleBookmark,
  getLinesByIndices,
  setCacheConfig,
  setWorkerConfig,
  removeWorkspaceFile,
} from './bridge_client';
import { makeEncodingChangeHandler } from './utils/encoding';
import { applyDisplayLayoutFields } from './utils/displayLayout';
import type { DisplayLayout } from './generated/rpc';
import { basename, panelIdForFile, removeFromSet } from './utils';
import { timingLog } from './utils/timing';
import { splitActivePanel, closeActivePanel } from './utils/editorPanels';
import { copyTextWithFeedback } from './utils/clipboard';
import { formatShortcut } from './constants/shortcuts';
import { ToastContainer, showToast } from './components/common/Toast';
import { exportVisibleContent } from './bridge_client';
import { downloadTextFile } from './utils/download';
import { useRecentFiles } from './hooks/useRecentFiles';

// 导入自定义 Hooks
import {
  useBridge,
  useUIState,
  useWorkspaceConfig,
  useRemotePathPicker,
  getBridgedCount,
  setBridgedCount,
  FileLoadedInfo,
} from './hooks';
import { useFileManagement } from './hooks/useFileManagement';
import { useLayerManagement } from './hooks/useLayerManagement';
import { useSearch } from './hooks/useSearch';
import { useSearchStore } from './store/searchStore';
import { useBookmarkLogic } from './hooks/useBookmarkLogic';
import { useBookmarks, invalidateBookmarkCache } from './hooks/useBookmarks';
import { useFileActions } from './hooks/useFileActions';
import { useBackendRecovery } from './hooks/useBackendRecovery';
import { useCommands } from './hooks/useCommands';
import { useSettings, SettingsProvider } from './hooks/useSettings';
import { useResponsive } from './hooks/useResponsive';
import { useFileWatch } from './hooks/useFileWatch';
import { useDisplayNavigation } from './hooks/useDisplayNavigation';
import { FILE_LOADING_MESSAGE } from './constants/statusMessages';

const AppContent: React.FC = () => {
  // ===== 设置管理 (Settings Management) =====
  const { settings, resolvedTheme, updateSetting } = useSettings();
  const { recentFiles, addRecentFile, removeRecentFile, clearRecentFiles } = useRecentFiles();

  // ===== 响应式布局 (Responsive Layout) =====
  const responsive = useResponsive();

  // ===== 文件管理 (File Management) =====
  // 负责维护当前打开的文件列表、激活的文件、分栏状态等。
  const fileManagement = useFileManagement();
  const {
    files,
    setFiles,
    activeFileId,
    activeFile,
    loadingFileIds,
    indexingFileIds,
    setIndexingFileIds,
    pendingCliFiles,
    setPendingCliFiles,
    processedCache,
    setProcessedCache,
    bridgedUpdateTrigger,
    triggerUpdate,
    setActiveFileId,
    handleFileActivate,
    handleFileRemove,
    handleFileClosed,
    addNewFiles,
    handleNativeFileSelect,
    handleNativeFolderSelect,
    handleOpenFileByPath,
    reopenFileForRecovery,
    fileInputRef,
    folderInputRef,
    handleFileUpload,
    handleFolderUpload,
    markFileLoaded,
    applyFileLoaded,
    invalidLogFile,
    clearInvalidLogFile,
  } = fileManagement;

  // dockview API ref（由 EditorArea onReady 注入）
  const dockApiRef = useRef<DockviewApi | null>(null);
  const [closedPanels, setClosedPanels] = useState<
    { fileId: string; path: string; name: string }[]
  >([]);
  const pendingJumpRef = useRef<{ path: string; line: number } | null>(null);
  // 索引进度态同步引用：索引期间忽略提前到达的 pipelineFinished，避免清零行数/隐藏进度
  const indexingFileIdsRef = useRef<Set<string>>(new Set());

  // 便捷访问器：获取当前激活文件的基础统计信息
  const fileName = activeFile?.name || '';
  const fileSize = activeFile?.size || 0;
  const activeProcessed = activeFileId ? processedCache[activeFileId] : null;
  const layerStats = activeProcessed?.layerStats || {};
  const searchMatchCount = activeProcessed?.searchMatchCount || 0;

  // ===== 图层管理 (Layer Management) =====
  // 负责管理针对每个文件的图层流水线配置。
  const layerManagement = useLayerManagement({
    activeFileId,
    activeFile,
    files,
    setFiles,
    searchQuery: '', // 将在 useSearch 之后连接
    searchConfig: { regex: false, caseSensitive: false },
  });

  const {
    layers,
    registry,
    selectedLayerId,
    setSelectedLayerId,
    past,
    future,
    layersFunctionalHash,
    updateLayers,
    addLayer,
    handleDrop,
    toggleLayer,
    removeLayer,
    undo,
    redo,
    canUndo,
    canRedo,
    presets,
    deletePreset,
    handleSavePresetWithName,
    applyPreset,
    saveStatus,
  } = layerManagement;

  // ===== 搜索状态 (Search State) =====
  // 集中管理搜索相关的视图状态（searchConfig.mode 由 useSearch 管理，find widget 经 LogViewerPanel 直读 store）

  // UI 状态控制 (UI State)
  // 处理各种面板显隐、滚动定位、进度条、工作区根目录等。
  // Note: 书签导航将在 uiState 返回后定义，使用 useEffect 注册
  // ===== 搜索功能逻辑 (Search Logic Hook) =====
  // Must be called BEFORE useUIState because UI state depends on search methods
  const activePanelId = useSearchStore((s) => s.activePanelId);
  const search = useSearch({
    activeFileId,
    activePanelId,
    layers,
    layersFunctionalHash,
    lineCount: activeFile?.lineCount || 0,
    searchMatchCount,
    setProcessedCache,
  });

  const {
    searchQuery,
    setSearchQuery,
    searchConfig,
    setSearchConfig,
    currentMatchRank,
    currentMatchIndex,
    isSearching,
    setIsSearching,
    currentMatchNumber,
    findNextSearchMatch,
    jumpToRank,
    clearSearch,
  } = search;

  // 清空搜索（Esc 第二段 / 关闭查找条）：清词、重置 rank/cache 计数
  const handleClearSearch = useCallback(() => {
    clearSearch();
    if (activeFileId) {
      setProcessedCache((prev) => {
        const newCache = { ...prev };
        newCache[activeFileId] = {
          ...(prev[activeFileId] || { layerStats: {}, searchMatchCount: 0 }),
          searchMatchCount: 0,
        };
        return newCache;
      });
    }
  }, [clearSearch, activeFileId, setProcessedCache]);

  const [canvasSelectedText, setCanvasSelectedText] = useState('');
  const selectionStats = useMemo(() => {
    const text = canvasSelectedText.trim();
    if (!text) return null;
    return { lines: text.split(/\r?\n/).length, chars: text.length };
  }, [canvasSelectedText]);
  const [isCommandPaletteVisible, setIsCommandPaletteVisible] = useState(false);
  const [isSettingsVisible, setIsSettingsVisible] = useState(false);
  const [isShortcutsVisible, setIsShortcutsVisible] = useState(false);
  const [isDebugVisible, setIsDebugVisible] = useState(false);
  // Apply search settings from useSettings
  useEffect(() => {
    if (
      settings.searchRegexDefault !== searchConfig.regex ||
      settings.searchCaseSensitiveDefault !== searchConfig.caseSensitive
    ) {
      setSearchConfig((prev) => ({
        ...prev,
        regex: settings.searchRegexDefault,
        caseSensitive: settings.searchCaseSensitiveDefault,
      }));
    }
  }, [settings.searchRegexDefault, settings.searchCaseSensitiveDefault]);

  // 同步缓存大小与并发预算到后端（启动时让持久化设置生效）
  useEffect(() => {
    setCacheConfig(settings.cacheSizeMB);
  }, [settings.cacheSizeMB]);
  useEffect(() => {
    setWorkerConfig(settings.maxWorkers);
  }, [settings.maxWorkers]);

  // ===== UI 状态控制 (UI State) =====
  // 处理各种面板显隐、滚动定位、进度条、工作区根目录等。
  // Note: 书签导航将在 uiState 返回后定义，使用 useEffect 注册
  const uiState = useUIState({
    undo,
    redo,
    setSearchQuery: (q: string) => search.setSearchQuery(q), // Connect to search logic
    searchQuery: search.searchQuery, // Connect to search logic
    canvasSelectedText,
    onToggleSidebar: () => {
      // 切换侧边栏显示/隐藏 - 使用 setTimeout 避免循环依赖
      setTimeout(() => {
        const currentWidth = sidebarWidth;
        setSidebarWidth(currentWidth > 0 ? 0 : 288);
      }, 0);
    },
    onOpenFile: () => {
      handleOpenFolder();
    },
    onOpenFolder: () => {
      handleOpenFolder();
    },
    onShowSearchHistory: () => {
      // Ctrl+H：打开激活面板的 find widget 并触发 focus
      const panelId = useSearchStore.getState().activePanelId;
      if (panelId) useSearchStore.getState().requestFocus(panelId);
    },
    onClearSearch: handleClearSearch,
  });

  const {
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
  } = uiState;

  // ===== 文件监视 (File Watch) =====
  const { watched, statuses, startWatching, stopWatching } = useFileWatch(
    files.filter((file) => file.wasOpen !== false).map((file) => file.id),
    ({ fileId, lineCount, rawLineCount, matchCount, displayLayout, size, generation, change }) => {
      if (generation > 0 && change !== 'append') invalidateBookmarkCache(fileId);
      setBridgedCount(fileId, lineCount);
      setFiles((prev) =>
        prev.map((file) =>
          file.id === fileId
            ? applyDisplayLayoutFields(
                { ...file, lineCount, rawCount: rawLineCount, size },
                displayLayout,
              )
            : file,
        ),
      );
      setProcessedCache((prev) => {
        const existing = prev[fileId];
        return {
          ...prev,
          [fileId]: {
            ...(existing ?? { layerStats: {}, searchMatchCount: 0 }),
            searchMatchCount: matchCount,
          },
        };
      });
      if (activeFileId === fileId) {
        setIsSearching(false);
        setIsProcessing(false);
      }
    },
  );
  const isWatching = !!activeFileId && !!watched[activeFileId];
  const activeWatch = activeFileId ? statuses[activeFileId] : undefined;
  const handleToggleWatch = useCallback(() => {
    if (!activeFileId) return;
    if (watched[activeFileId]) stopWatching(activeFileId);
    else startWatching(activeFileId);
  }, [activeFileId, watched, startWatching, stopWatching]);

  // ===== 书签数据管理 (Bookmarks Data Management) =====
  // 集中管理当前文件的书签状态、备注和预览
  const {
    bookmarks,
    previews: bookmarkPreviews,
    danglingBookmarks,
    toggle: handleToggleBookmark,
    updateComment: handleUpdateBookmarkComment,
    clear: handleClearBookmarks,
    jumpTo: handleJumpToBookmark,
  } = useBookmarks(activeFileId, activeWatch?.generation);

  // 折叠布局变化时同步有效搜索匹配数（状态栏计数与结果列表据此刷新）
  const handleDisplayLayoutApplied = useCallback(
    (fileId: string, layout: DisplayLayout) => {
      setProcessedCache((prev) => {
        const existing = prev[fileId];
        if (existing?.searchMatchCount === layout.searchMatchCount) return prev;
        return {
          ...prev,
          [fileId]: {
            ...(existing ?? { layerStats: {}, searchMatchCount: 0 }),
            searchMatchCount: layout.searchMatchCount,
          },
        };
      });
    },
    [setProcessedCache],
  );

  // ===== 折叠显示布局与物理行导航 =====
  const {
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
  } = useDisplayNavigation({
    activeFileId,
    setFiles,
    highlightedPhysical,
    findNextSearchMatch,
    handleJumpToLine,
    handleJumpToBookmark,
    setHighlightedIndex,
    setHighlightedPhysical,
    onDisplayLayoutApplied: handleDisplayLayoutApplied,
  });

  const handleCollapseAllHiddenRuns = useCallback(() => {
    void collapseAllHiddenRuns();
  }, [collapseAllHiddenRuns]);

  // ===== 书签快捷键导航 (Bookmark Shortcuts) =====
  useBookmarkLogic({
    activeFileId,
    highlightedPhysical,
    setHighlightedIndex,
    setHighlightedPhysical,
    setScrollToIndex,
    onDisplayLayoutObserved: applyDisplayLayout,
  });

  // 折叠/过滤视图下 highlightedIndex 是显示行索引；当前行显示与跳转框预填统一使用物理行号。
  const currentLineNumber = highlightedPhysical !== null ? highlightedPhysical + 1 : undefined;
  // F2/Shift+F2 快捷键跳转到上/下一个书签
  const [isLayerProcessing, setIsLayerProcessing] = React.useState(false);

  // ===== 工作区持久化 (Workspace Config Persistence) =====
  // 自动将当前打开的文件和图层配置保存到本地磁盘（.loglayer 目录），
  // 布局经 kv['layout'] 随工作区持久化（EditorArea 通过 onLayoutChange 回写）。
  const {
    layout: editorLayout,
    saveLayout,
    restoreState,
  } = useWorkspaceConfig({
    workspaceRoot,
    files,
    setFiles,
    activeFileId,
    setActiveFileId,
    activeFilePath: activeFile?.path,
    handleFileActivate,
  });

  // ===== 桥接层集成 (Bridge Integration) =====
  // 监听来自 Python 后端的信号（文件加载完成、搜索完成、统计完成等）。
  const {
    bridgeApi,
    activeFileIdRef,
    setActiveFileId: setBridgeActiveFileId,
  } = useBridge({
    // 当后端成功解析并建立文件索引后触发
    onFileLoaded: (fileId: string, info: FileLoadedInfo) => {
      timingLog('signal.fileLoaded', fileId, `lines=${info.lineCount}`);
      indexingFileIdsRef.current.delete(fileId);

      // 状态更新器只做列表合并；副作用在 applyFileLoaded 内部、更新器之外执行。
      // 关闭文件/未知非 CLI 文件的迟到信号直接忽略，避免激活已关闭文件。
      if (!applyFileLoaded(fileId, info)) {
        logger.debug('App', `Ignoring onFileLoaded for closed file: ${fileId}`);
        return;
      }

      // 重新索引完成，书签缓存失效（下次切换该文件时重新拉取）
      invalidateBookmarkCache(fileId);

      // 单阶段完整索引：fileLoaded 只在完整索引完成后发出一次
      triggerUpdate();
      setIsProcessing(false);
      setOperationStatus(null);
      markFileLoaded(fileId);
      if (info.path) addRecentFile(info.path, info.name);
      const pendingJump = pendingJumpRef.current;
      if (pendingJump) {
        if (info.path && pathsEqual(info.path, pendingJump.path)) {
          pendingJumpRef.current = null;
          setTimeout(() => {
            void revealPhysicalAndJump(fileId, pendingJump.line - 1);
          }, 0);
        }
      }
      setIndexingFileIds((prev) => removeFromSet(prev, fileId));
    },

    // 当后端 Pipeline 运行结束（过滤/搜索合并）后触发
    onPipelineFinished: (fileId, newTotal, matchCount, displayLayout) => {
      timingLog('signal.pipelineFinished', fileId, `total=${newTotal} matches=${matchCount}`);
      if (indexingFileIdsRef.current.has(fileId)) {
        logger.debug('App', `Ignoring pipelineFinished while indexing: ${fileId}`);
        return;
      }
      setBridgedCount(fileId, newTotal);
      setFiles((prev) =>
        prev.map((f) =>
          f.id === fileId
            ? applyDisplayLayoutFields({ ...f, lineCount: newTotal }, displayLayout)
            : f,
        ),
      );
      setProcessedCache((prev) => {
        const newCache = { ...prev };
        newCache[fileId] = {
          ...(prev[fileId] || {}),
          searchMatchCount: matchCount,
        } as ProcessedCache;
        return newCache;
      });
      triggerUpdate();

      if (activeFileIdRef.current === fileId) {
        // [perf-deepening] 在途搜索结果应用后推进已应用序号（残留/重复信号判定的依据）
        const pendingPanelId = useSearchStore.getState().activePanelId;
        if (pendingPanelId) {
          const pendingTab = useSearchStore.getState().tabs[pendingPanelId];
          if (pendingTab && pendingTab.requestSeq > pendingTab.consumedSeq) {
            useSearchStore.getState().markSearchConsumed(pendingPanelId);
          }
        }
        setOperationStatus(null);
        setIsProcessing(false);
        setIsSearching(false);
        setIndexingFileIds((prev) => removeFromSet(prev, fileId));

        // [BUG FIX 3] Nearest jumping after search finishes
        // If we are in searching mode and no rank is selected yet, jump to the nearest!
        if (searchQuery && matchCount > 0 && currentMatchRank === -1) {
          // Use a tiny timeout to let React finish the current state update cycle (setProcessedCache)
          // so the subsequent findNextSearchMatchWithJump sees the correct matchCount.
          setTimeout(() => {
            findNextSearchMatchWithJump('next');
          }, 0);
        }
      }
    },

    // 当后端各图层统计数据计算完成后触发
    onStatsFinished: (fileId, stats) => {
      timingLog('signal.statsFinished', fileId);
      setProcessedCache((prev) => applyStatsFinished(prev, fileId, stats));
    },

    // 监听各种后台任务的进度（Indexing, Pipeline, Searching 等）
    onOperationStarted: (fileId, op) => {
      timingLog('signal.operationStarted', fileId, `op=${op}`);
      if (op === 'indexing') {
        indexingFileIdsRef.current.add(fileId);
        setIndexingFileIds((prev) => new Set(prev).add(fileId));
      }

      if (activeFileIdRef.current === fileId) {
        setOperationStatus({ op, progress: 0 });
        setLoadingProgress(0);
        if (op === 'searching') setIsSearching(true);
        else setIsProcessing(true);
      }
    },

    onOperationProgress: (fileId, op, progress) => {
      if (activeFileIdRef.current === fileId) {
        setOperationStatus({ op, progress });
        setLoadingProgress(progress);
      }
    },

    onOperationError: (fileId, op, message) => {
      if (op === 'indexing') {
        indexingFileIdsRef.current.delete(fileId);
        setIndexingFileIds((prev) => removeFromSet(prev, fileId));
      }
      if (activeFileIdRef.current === fileId) {
        setOperationStatus({ op, progress: 0, error: message });
        setIsProcessing(false);
        setIsSearching(false);
      }
    },

    // 处理从 CLI 启动时排队解析的文件
    onPendingFilesCount: (count) => {
      setPendingCliFiles(count);
    },

    // 处理从 CLI 启动时传入的文件夹路径
    onWorkspaceOpened: (path) => {
      setWorkspaceRoot({ path, name: basename(path) });
    },
  });

  // WebSocket 重连后对账恢复后端缺失的打开文件（原 fileId/path 重开 + 重同步图层/搜索）
  useBackendRecovery({
    bridgeApi,
    files,
    reopenFile: reopenFileForRecovery,
  });

  // 保持 bridge 层的引用与当前激活文件一致
  useEffect(() => {
    setBridgeActiveFileId(activeFileId);
  }, [activeFileId, setBridgeActiveFileId]);

  // 导航到下一个搜索匹配项，并自动滚动到底部/指定行已被移动到上方

  // ===== 远程路径选择器 (Remote Path Picker) =====
  // 用于 --no-browser 模式下替代原生文件对话框
  const remotePathPicker = useRemotePathPicker();
  const {
    isOpen: isRemotePickerOpen,
    mode: remotePickerMode,
    listDirectory: remoteListDirectory,
    onSelect: handleRemotePathSelect,
    onOpenChange: setRemotePickerOpen,
  } = remotePathPicker;

  // 远程选择器的确认回调
  const [remotePickerCallback, setRemotePickerCallback] = useState<
    ((result: { path: string; isDir: boolean }) => void) | null
  >(null);

  // 打开远程统一选择器
  const openRemotePicker = useCallback(
    (callback: (result: { path: string; isDir: boolean }) => void) => {
      setRemotePickerCallback(() => callback);
      remotePathPicker.openPathPicker();
    },
    [remotePathPicker],
  );

  // 处理远程选择器结果
  const handleRemotePathSelected = useCallback(
    (path: string, isDir: boolean) => {
      handleRemotePathSelect(path, isDir);
      if (remotePickerCallback) {
        remotePickerCallback({ path, isDir });
        setRemotePickerCallback(null);
      }
    },
    [handleRemotePathSelect, remotePickerCallback],
  );

  // 处理远程选择器关闭
  const handleRemotePickerClose = useCallback(
    (open: boolean) => {
      setRemotePickerOpen(open);
      if (!open) {
        setRemotePickerCallback(null);
      }
    },
    [setRemotePickerOpen],
  );

  // 文件操作编排（统一打开/编辑器内打开/激活加载）提取至 useFileActions
  const { openFileInEditor, handleFileActivateWithLoad, handleOpenFolder } = useFileActions({
    dockApiRef,
    files,
    handleFileActivate,
    handleNativeFolderSelect,
    setWorkspaceRoot,
    openRemotePicker,
    handleOpenFileByPath,
  });

  // 切换文件时清除上一文件的行号指示，避免空文件状态栏显示旧行号。
  useEffect(() => {
    setHighlightedIndex(null);
    setHighlightedPhysical(null);
    setScrollToIndex(null);
  }, [activeFileId, setHighlightedIndex, setHighlightedPhysical, setScrollToIndex]);

  useEffect(() => {
    setClosedPanels([]);
    pendingJumpRef.current = null;
  }, [workspaceRoot?.path]);

  // 从历史中删除文件（前端列表移除 + 后端持久化删除）
  const handleFileRemoveFromHistory = useCallback(
    (fileId: string) => {
      const file = files.find((f) => f.id === fileId);
      const path = file?.path;
      setFiles((prev) => prev.filter((f) => f.id !== fileId));
      if (path && workspaceRoot?.path) {
        removeWorkspaceFile(workspaceRoot.path, path).catch((e) =>
          logger.error('App', `Failed to remove history file ${path}:`, e),
        );
      }
    },
    [files, setFiles, workspaceRoot],
  );

  // ===== 应用级交互 =====
  const toggleSidebar = useCallback(() => {
    setSidebarWidth((width) => (width > 0 ? 0 : 288));
  }, [setSidebarWidth]);

  const toggleInspector = useCallback(() => {
    setInspectorWidth((width) => (width > 0 ? 0 : 300));
  }, [setInspectorWidth]);

  const adjustFontSize = useCallback(
    (delta: number) => {
      const next = Math.min(24, Math.max(10, settings.fontSize + delta));
      updateSetting('fontSize', next);
      showToast(`字体大小 ${next}px`, 'info');
    },
    [settings.fontSize, updateSetting],
  );

  const resetFontSize = useCallback(() => {
    updateSetting('fontSize', 12);
    showToast('字体大小已重置为 12px', 'info');
  }, [updateSetting]);

  const zoomIn = useCallback(() => adjustFontSize(1), [adjustFontSize]);
  const zoomOut = useCallback(() => adjustFontSize(-1), [adjustFontSize]);

  const toggleTheme = useCallback(() => {
    updateSetting('theme', resolvedTheme === 'dark' ? 'light' : 'dark');
  }, [resolvedTheme, updateSetting]);

  const handleSplitPanel = useCallback((direction: 'right' | 'below') => {
    splitActivePanel(dockApiRef.current, direction);
  }, []);

  const handleClosePanel = useCallback(() => {
    closeActivePanel(dockApiRef.current);
  }, []);

  const handleCopyActiveFilePath = useCallback(() => {
    const path = activeFile?.path;
    if (!path) return;
    void copyTextWithFeedback(path, '已复制文件路径', path);
  }, [activeFile?.path]);

  const handleRemoveFilterLayer = useCallback(
    (id: string) => {
      updateLayers((prev) => prev.filter((layer) => layer.id !== id));
    },
    [updateLayers],
  );

  const handleSelectFilterLayer = useCallback(
    (id: string) => {
      setSelectedLayerId(id);
      if (inspectorWidth === 0) setInspectorWidth(300);
    },
    [setSelectedLayerId, inspectorWidth, setInspectorWidth],
  );

  const handleClearSearchFilter = useCallback(() => {
    setSearchConfig((prev) => ({ ...prev, mode: 'highlight' }));
  }, [setSearchConfig]);

  const handleExportVisible = useCallback(
    async (format: 'txt' | 'json' | 'csv') => {
      if (!activeFileId) return;
      const result = await exportVisibleContent(activeFileId, format, true);
      if (result.error || !result.content) {
        showToast('导出失败', 'error', { description: result.error ?? '没有可导出的内容' });
        return;
      }
      const mime =
        format === 'json'
          ? 'application/json;charset=utf-8'
          : format === 'csv'
            ? 'text/csv;charset=utf-8'
            : 'text/plain;charset=utf-8';
      downloadTextFile(result.content, result.filename ?? `logs.${format}`, mime);
      showToast(
        result.truncated ? '导出完成（已截断）' : '导出完成',
        result.truncated ? 'warning' : 'success',
        {
          description: `${result.lineCount?.toLocaleString() ?? ''} 行${
            result.truncated ? '，仅导出前 100,000 行' : ''
          }`,
        },
      );
    },
    [activeFileId],
  );

  const handleReopenClosedPanel = useCallback(() => {
    const [entry] = closedPanels;
    if (!entry) return;
    setClosedPanels((prev) => prev.slice(1));
    const existing = files.find((file) => file.path === entry.path || file.id === entry.fileId);
    if (existing) {
      handleFileActivateWithLoad(existing.id);
      return;
    }
    if (entry.path) handleOpenFileByPath(entry.path, entry.name);
  }, [closedPanels, files, handleFileActivateWithLoad, handleOpenFileByPath]);

  const handleWorkspaceResult = useCallback(
    (path: string, line: number, query: string, config: SearchConfig) => {
      const existing = files.find((file) => file.path && pathsEqual(file.path, path));
      // 将产生结果的查询写入目标面板的 per-tab 状态：
      // 面板尚未创建时 id 仍稳定（路径 hash），创建后自然复用。
      if (query) {
        const panelId = panelIdForFile(existing?.path ?? path);
        const searchState = useSearchStore.getState();
        searchState.ensureTab(panelId);
        searchState.setQuery(panelId, query);
        searchState.setConfig(panelId, { ...config, mode: 'highlight' });
      }
      if (existing) {
        handleFileActivateWithLoad(existing.id);
        if ((existing.rawCount ?? existing.lineCount) > 0) {
          void revealPhysicalAndJump(existing.id, line - 1);
        } else {
          pendingJumpRef.current = { path, line };
        }
        return;
      }
      pendingJumpRef.current = { path, line };
      handleOpenFileByPath(path, basename(path));
    },
    [files, handleFileActivateWithLoad, handleOpenFileByPath, revealPhysicalAndJump],
  );

  const handleEditorFileClosed = useCallback(
    (fileId: string) => {
      const file = files.find((item) => item.id === fileId);
      if (file?.path && file.wasOpen !== false) {
        setClosedPanels((prev) =>
          [
            { fileId, path: file.path as string, name: file.name },
            ...prev.filter((entry) => entry.path !== file.path),
          ].slice(0, 20),
        );
      }
      handleFileClosed(fileId);
    },
    [files, handleFileClosed],
  );

  // ===== 命令面板 (Command Palette) =====
  const commands = useCommands({
    handleOpenFolder,
    handleToggleWatch,
    findNextSearchMatchWithJump,
    setIsGoToLineVisible,
    setActiveView,
    setIsCommandPaletteVisible,
    setIsSettingsVisible,
    setIsShortcutsVisible,
    setIsDebugVisible,
    addLayer,
    activeFileId,
    activeFile,
    bookmarks,
    onSplitPanel: handleSplitPanel,
    onClosePanel: handleClosePanel,
    onCopyActiveFilePath: handleCopyActiveFilePath,
    onToggleSidebar: toggleSidebar,
    onToggleInspector: toggleInspector,
    onZoomIn: zoomIn,
    onZoomOut: zoomOut,
    onResetZoom: resetFontSize,
    onToggleTheme: toggleTheme,
    canReopenClosed: closedPanels.length > 0,
    onReopenClosed: handleReopenClosedPanel,
    onExportVisible: handleExportVisible,
    onCollapseAllHiddenRuns: handleCollapseAllHiddenRuns,
  });

  return (
    <div
      className="flex flex-col h-screen select-none overflow-hidden text-sm bg-theme-base text-primary"
      onDragOver={(e) => {
        // 关键修复：防止浏览器默认的拖拽操作（如直接打开文件）
        // 这样组件内部的 Drop 区域才能正常工作。
        e.preventDefault();
        e.dataTransfer.dropEffect = 'move';
      }}
    >
      {/* 隐藏的文件上传 Input 控件 */}
      <input
        ref={fileInputRef as any}
        type="file"
        multiple
        style={{ display: 'none' }}
        onChange={handleFileUpload}
        accept=".log,.txt,.json,.gz,*"
      />
      <input
        ref={folderInputRef as any}
        type="file"
        style={{ display: 'none' }}
        onChange={handleFolderUpload}
        // @ts-expect-error - webkitdirectory 是非标准属性，用于选择目录
        webkitdirectory=""
        directory=""
        multiple
      />

      {/* 顶部标题栏：md+ 用对称三列网格，命令入口始终相对标题栏居中 */}
      <div className="h-9 bg-tertiary flex sm:grid sm:grid-cols-[minmax(0,1fr)_minmax(0,28rem)_minmax(0,1fr)] items-center px-3 border-b border-subtle shrink-0 gap-3">
        <div className="flex items-center space-x-4 min-w-0">
          <span className="text-theme-accent-text font-black tracking-tighter flex items-center cursor-default shrink-0">
            <svg className="w-5 h-5 mr-2" viewBox="0 0 24 24" fill="currentColor">
              <path d="M12 2L2 7l10 5 10-5-10-5-10-5zM2 17l10 5 10-5-10-5-10 5zM2 12l10 5 10-5-10-5-10 5z" />
            </svg>
            <span className="inline sm:hidden md:inline">LogLayer</span>
          </span>
        </div>

        {/* 命令中心：让主要操作无需记忆快捷键即可发现 */}
        <button
          type="button"
          onClick={() => setIsCommandPaletteVisible(true)}
          className="hidden sm:flex items-center gap-2 w-full max-w-md mx-auto min-w-0 px-2.5 py-1 rounded bg-theme-base border border-theme-default text-theme-muted hover:text-theme-secondary hover:border-theme-subtle transition-colors cursor-pointer"
          title={`搜索命令 (${formatShortcut('Mod+Shift+P')})`}
        >
          <Search size={12} className="shrink-0" />
          <span className="text-[12px] truncate">搜索命令…</span>
          <kbd className="ml-auto shrink-0 text-[11px] font-mono px-1 py-0.5 rounded border border-theme-subtle text-theme-muted">
            {formatShortcut('Mod+Shift+P')}
          </kbd>
        </button>

        <div className="flex items-center gap-2 min-w-0 ml-auto md:justify-self-end">
          <div className="text-[11px] text-theme-muted font-mono truncate max-w-[14rem] min-w-0 sm:hidden md:block">
            {fileName || (isProcessing ? `${FILE_LOADING_MESSAGE}...` : '就绪')}
            {files.length > 1 && ` (+${files.length - 1})`}
          </div>
          <button
            onClick={() => handleSplitPanel('right')}
            disabled={!activeFileId}
            className="p-1 rounded text-theme-muted hover:text-theme-primary hover:bg-theme-elevated disabled:opacity-40 disabled:hover:bg-transparent disabled:cursor-not-allowed transition-colors"
            title={`向右分屏 (${formatShortcut('Mod+\\')})`}
            aria-label="向右分屏"
          >
            <Columns2 size={14} />
          </button>
          {/* 右侧操作台折叠按钮（与左侧 sidebar 折叠对称） */}
          <button
            onClick={toggleInspector}
            className={`p-1 rounded transition-colors ${inspectorWidth > 0 ? 'text-theme-muted hover:text-theme-primary hover:bg-theme-elevated' : 'text-theme-muted'}`}
            title={inspectorWidth > 0 ? '折叠右侧操作台' : '展开右侧操作台'}
          >
            <svg className="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              {inspectorWidth > 0 ? (
                <path
                  strokeLinecap="round"
                  strokeLinejoin="round"
                  strokeWidth="2"
                  d="M9 5l7 7-7 7"
                />
              ) : (
                <path
                  strokeLinecap="round"
                  strokeLinejoin="round"
                  strokeWidth="2"
                  d="M15 19l-7-7 7-7"
                />
              )}
            </svg>
          </button>
        </div>
      </div>

      {/* 顶部进度条 - 使用绝对定位防止布局跳动 */}
      <div className="absolute top-9 left-0 right-0 h-0.5 z-50 pointer-events-none">
        {(isProcessing || isLayerProcessing) && (
          <div
            className={`h-full bg-theme-accent transition-all duration-300 ${isLayerProcessing ? 'animate-pulse' : ''}`}
            style={{ width: isLayerProcessing ? '100%' : `${loadingProgress}%` }}
          />
        )}
      </div>

      <div className="flex-1 flex overflow-hidden">
        {/* 左侧边栏与视图切换区（提取至 SidebarView） */}
        <SidebarView
          activeView={activeView}
          panelView={sidebarView}
          setActiveView={setActiveView}
          sidebarWidth={sidebarWidth}
          setSidebarWidth={setSidebarWidth}
          isMobile={responsive.isMobile}
          workspaceRoot={workspaceRoot}
          files={files}
          activeFileId={activeFileId}
          activeFile={activeFile}
          searchConfig={searchConfig}
          setSearchConfig={setSearchConfig}
          searchQuery={searchQuery}
          setSearchQuery={setSearchQuery}
          searchMatchCount={searchMatchCount}
          currentMatchNumber={currentMatchNumber}
          pipelineRevision={bridgedUpdateTrigger}
          layoutRevision={activeFile?.layoutRevision ?? 0}
          isWatching={isWatching}
          hasNewContent={false}
          onToggleWatch={handleToggleWatch}
          onOpenSettings={() => setIsSettingsVisible(true)}
          onOpenFileByPath={handleOpenFileByPath}
          onOpen={handleOpenFolder}
          onFileActivate={handleFileActivateWithLoad}
          onFileRemove={handleFileRemove}
          onFileRemoveFromHistory={handleFileRemoveFromHistory}
          onFindNavigate={findNextSearchMatchWithJump}
          onJumpToLine={jumpToPhysical}
          onJumpToRank={jumpToRank}
          onWorkspaceResult={handleWorkspaceResult}
          recentFiles={recentFiles}
          onOpenRecent={handleOpenFileByPath}
          onRemoveRecent={removeRecentFile}
          onClearRecent={clearRecentFiles}
        />

        {/* 主内容区域：显示日志视图或帮助文档 */}
        <div className="flex-1 flex flex-col min-w-0 min-h-0 bg-theme-base relative select-text overflow-hidden">
          {activeView === 'help' ? (
            <HelpPanel />
          ) : (
            <>
              {/* 插件固定槽位：editor_toolbar（无插件时渲染 null） */}
              <PluginWidgetSlot
                slot="editor_toolbar"
                className="flex items-center gap-2 px-2 py-1 border-b border-subtle bg-theme-base shrink-0"
              />
              {activeFile && (
                <FilterBar
                  layers={layers}
                  registry={registry}
                  searchQuery={searchQuery}
                  searchConfig={searchConfig}
                  onSelectLayer={handleSelectFilterLayer}
                  onRemoveLayer={handleRemoveFilterLayer}
                  onClearSearchFilter={handleClearSearchFilter}
                  hiddenRunCount={activeFile.hiddenRunCount ?? 0}
                  expandedRunCount={activeFile.expandedRunCount ?? 0}
                  onCollapseAll={handleCollapseAllHiddenRuns}
                />
              )}
              {/* 中间编辑器区域（dockview 分屏承载） */}
              <EditorArea
                files={files}
                activeFileId={activeFileId}
                loadingFileIds={loadingFileIds}
                indexingFileIds={indexingFileIds}
                indexingProgress={loadingProgress}
                pendingCliFiles={pendingCliFiles}
                processedCache={processedCache}
                bridgedUpdateTrigger={bridgedUpdateTrigger}
                searchQuery={searchQuery}
                searchConfig={searchConfig}
                activeView={activeView}
                scrollToIndex={scrollToIndex}
                highlightedIndex={highlightedIndex}
                settings={settings}
                resolvedTheme={resolvedTheme}
                watchStatuses={statuses}
                watchedFiles={watched}
                bookmarks={bookmarks}
                restoreState={restoreState}
                onOpen={handleOpenFolder}
                onLineClick={selectLine}
                onToggleHiddenRun={toggleHiddenRun}
                onDisplayLayoutObserved={applyDisplayLayout}
                onAddLayer={(type, config) => addLayer(type, config)}
                onToggleBookmark={handleToggleBookmark}
                onUpdateBookmarkComment={handleUpdateBookmarkComment}
                onSelectedTextChange={setCanvasSelectedText}
                onFindNavigate={findNextSearchMatchWithJump}
                onFileActivated={(fileId) => setActiveFileId(fileId)}
                onFileClosed={handleEditorFileClosed}
                onApiReady={(api) => {
                  dockApiRef.current = api;
                }}
                onFileDrop={(paths) => addNewFiles(paths)}
                initialLayout={editorLayout}
                onLayoutChange={saveLayout}
              />
            </>
          )}
        </div>

        {/* 右侧操作台（当前文件：文件栏/图层/书签） */}
        <InspectorDock
          activeFile={activeFile}
          layers={layers}
          selectedLayerId={selectedLayerId}
          setSelectedLayerId={setSelectedLayerId}
          layerStats={layerStats}
          inspectorWidth={inspectorWidth}
          setInspectorWidth={setInspectorWidth}
          isMobile={responsive.isMobile}
          bookmarks={bookmarks}
          bookmarkPreviews={bookmarkPreviews}
          danglingBookmarks={danglingBookmarks}
          presets={presets}
          canUndo={canUndo}
          canRedo={canRedo}
          saveStatus={saveStatus}
          onLayerRemove={removeLayer}
          onLayerToggle={(id) => toggleLayer(id)}
          onLayerUpdate={(id, update) =>
            updateLayers((prev) => prev.map((l) => (l.id === id ? { ...l, ...update } : l)))
          }
          onLayerDrop={(draggedId, targetId, position) => handleDrop(draggedId, targetId, position)}
          onAddLayer={addLayer}
          onJumpToLine={(idx) =>
            handleJumpToLine(idx, activeFile?.displayCount ?? activeFile?.lineCount ?? 0)
          }
          onUndo={undo}
          onRedo={redo}
          onPresetApply={applyPreset}
          onPresetDelete={deletePreset}
          onSavePresetWithName={handleSavePresetWithName}
          onToggleBookmark={handleToggleBookmark}
          onClearBookmarks={handleClearBookmarks}
          onJumpToBookmark={jumpToBookmarkIndex}
        />
      </div>

      <StatusBar
        lines={activeFile?.lineCount || 0}
        totalLines={activeFile?.rawCount || 0}
        size={fileSize}
        isProcessing={isProcessing || (activeFileId ? loadingFileIds.has(activeFileId) : false)}
        isLayerProcessing={isLayerProcessing}
        isSearching={isSearching}
        operationStatus={operationStatus}
        searchMatchCount={searchMatchCount}
        hiddenRunCount={activeFile?.hiddenRunCount ?? 0}
        currentLine={currentLineNumber}
        selectionStats={selectionStats}
        hasActiveFile={Boolean(activeFile)}
        pendingCliFiles={pendingCliFiles}
        isWatching={isWatching}
        watchState={activeWatch?.state}
        encoding={activeFile?.encoding}
        encodingLabel={activeFile?.encodingLabel}
        encodingSource={activeFile?.encodingSource}
        onEncodingChange={makeEncodingChangeHandler(activeFileId)}
        onGoToLine={() => setIsGoToLineVisible(true)}
        onOpenSettings={() => setIsSettingsVisible(true)}
        onOpenShortcuts={() => setIsShortcutsVisible(true)}
      />

      {/* 应用级浮层（提取至 AppOverlays） */}
      <AppOverlays
        isRemotePickerOpen={isRemotePickerOpen}
        remotePickerMode={remotePickerMode}
        onRemotePickerClose={handleRemotePickerClose}
        onRemotePathSelected={handleRemotePathSelected}
        remoteListDirectory={remoteListDirectory}
        commands={commands}
        isCommandPaletteVisible={isCommandPaletteVisible}
        setIsCommandPaletteVisible={setIsCommandPaletteVisible}
        isSettingsVisible={isSettingsVisible}
        setIsSettingsVisible={setIsSettingsVisible}
        onOpenShortcuts={() => {
          setIsSettingsVisible(false);
          setIsShortcutsVisible(true);
        }}
        isDebugVisible={isDebugVisible}
        setIsDebugVisible={setIsDebugVisible}
        isShortcutsVisible={isShortcutsVisible}
        setIsShortcutsVisible={setIsShortcutsVisible}
        isGoToLineVisible={isGoToLineVisible}
        setIsGoToLineVisible={setIsGoToLineVisible}
        goToLineFocusRequest={goToLineFocusRequest}
        totalLines={gotoLineTotalLines(activeFile)}
        currentLine={currentLineNumber}
        onGoToLine={(lineNum) => {
          setIsGoToLineVisible(false);
          jumpToLineNumber(lineNum);
        }}
        invalidLog={
          invalidLogFile
            ? {
                path: invalidLogFile.path,
                name: invalidLogFile.name,
                inspection: invalidLogFile.inspection,
              }
            : null
        }
        onInvalidLogClose={clearInvalidLogFile}
        onInvalidLogOpenFile={(path, encoding, name) => {
          clearInvalidLogFile();
          addNewFiles([{ name, path, encoding }], true);
        }}
      />

      <ToastContainer />
    </div>
  );
};

const App: React.FC = () => {
  return (
    <SettingsProvider>
      <AppContent />
    </SettingsProvider>
  );
};

export default App;
