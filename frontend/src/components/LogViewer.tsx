import { isDebugEnabled, logger } from '../utils/logger';
import React, { useRef, useState, useEffect, useLayoutEffect, useCallback, useMemo } from 'react';
import type { FileWatchStatus } from '../hooks/useFileWatch';
import { LogLine, LogLayer, LayerType } from '../types';
import { readDisplayRows } from '../bridge_client';
import type { DisplayLayout, DisplayRow } from '../generated/rpc';
import { ErrorBoundary } from './ErrorBoundary';
import { LOG_VIEWER, computeGutterWidth } from '../constants';
import { getLogViewerColors } from '../theme';
import { AppSettings } from '../hooks/useSettings';
import { LogRow } from './logViewer/LogRow';
import { FoldPlaceholderRow } from './logViewer/FoldPlaceholderRow';
import { LogViewerOverlays } from './logViewer/LogViewerOverlays';
import type { CommentPopoverState, ContextMenuState } from './logViewer/LogViewerOverlays';
import { computeRevealScrollTop } from '../utils/revealScroll';
import { trapTabFocus } from '../utils/keyboard';
import { computePrefetchRange, computeMissingRanges } from '../utils/prefetchRange';
import { applyLineWindow, isCompleteLineWindow } from '../utils/lineWindow';
import { buildLayerPlan } from '../rendering/layerPlan';
import { computeViewportTranslateY } from '../utils/viewportTranslate';
import { useVirtualScroll } from '../hooks/useVirtualScroll';
import { useViewerGeometry } from '../hooks/useViewerGeometry';
import { readScrollPosition, rememberScrollPosition } from '../utils/scrollMemory';
import { PerformanceIndicator } from './PerformanceIndicator';
import { VirtualScrollbar } from './VirtualScrollbar';
import { FILE_LOADING_MESSAGE, SEARCHING_MESSAGE } from '../constants/statusMessages';

interface LogViewerProps {
  /** 当前显示行总数（可见行 + 展开上下文 + 前导占位；虚拟滚动坐标） */
  totalLines: number;
  /** 当前可见命中行数（状态/虚拟序号列宽/折叠判定；缺省退化为 totalLines） */
  visibleLineCount?: number;
  /** 宿主显示布局修订号（显示索引缓存失效与过期窗口校验） */
  layoutRevision?: number;
  /** 当前已展开隐藏段数量（仅展开状态变化时才需要清空按显示索引缓存的行） */
  expandedRunCount?: number;
  fileId: string | null;
  /** 稳定标识（如文件路径），用于跨重挂载持久化滚动位置 */
  scrollKey?: string;
  searchQuery: string;
  searchConfig: { regex: boolean; caseSensitive: boolean; wholeWord?: boolean };
  scrollToIndex?: number | null;
  highlightedIndex?: number | null;
  isSearching?: boolean;
  isIndexing?: boolean;
  indexingProgress?: number;
  onLineClick?: (index: number, physicalIndex?: number) => void;
  /** 展开/折叠隐藏段（由上层调用宿主并更新显示布局） */
  onToggleHiddenRun?: (runStart: number, expanded: boolean) => void | Promise<void>;
  /** 窗口响应携带更新的布局时通知上层（如其他面板改变布局） */
  onDisplayLayoutObserved?: (layout: DisplayLayout) => void;
  onAddLayer?: (type: LayerType, config?: any) => void;
  onVisibleRangeChange?: (startIndex: number, endIndex: number) => void;
  onToggleBookmark?: (lineIndex: number) => void;
  onUpdateBookmarkComment?: (lineIndex: number, comment: string) => void;
  onSelectedTextChange?: (text: string) => void;
  updateTrigger?: number;
  /** 当前文件的图层列表（前端渲染器按此计算图层高亮/行样式，替代后端逐行计算） */
  layers?: LogLayer[];
  /** 是否为 JSON Lines 文件（自动追加结构化渲染器，仅作用于可见行） */
  jsonLines?: boolean;
  layerStats?: Record<string, { count: number; distribution: number[] }>;
  bookmarks?: Record<number, string>;
  settings?: AppSettings;
  resolvedTheme?: 'dark' | 'light';
  watching?: boolean;
  watchStatus?: FileWatchStatus;
  /** 原始文件行数（物理行号显示与虚拟列折叠判定；缺省时退化为 totalLines） */
  rawLineCount?: number;
  /** 设置项：显示虚拟行号（默认 true） */
  showVirtualLineNumbers?: boolean;
  /** 当前面板是否为激活面板（监视浮层只在激活面板显示） */
  isActive?: boolean;
}

// 右键菜单与视口边缘的最小间距（与 BookmarkPopover 一致）
const CONTEXT_MENU_VIEWPORT_MARGIN = 8;

// 渲染依赖引用稳定（React.memo 生效前提）：默认空配置用 module 级冻结常量，
// 重渲染间引用恒定，避免「未配置图层/书签」时每次新建对象导致 LogRow 浅比较失效。
const EMPTY_LAYERS: LogLayer[] = [];
Object.freeze(EMPTY_LAYERS);
const EMPTY_BOOKMARKS: Record<number, string> = {};
Object.freeze(EMPTY_BOOKMARKS);

// DisplayRow -> LogLine 适配对象缓存：保证同一 DisplayRow 引用稳定，避免破坏 LogRow memo 浅比较。
const displayLineCache = new WeakMap<DisplayRow & { kind: 'line' }, LogLine>();
function toLogLine(row: Extract<DisplayRow, { kind: 'line' }>): LogLine {
  let line = displayLineCache.get(row);
  if (!line) {
    line = {
      index: row.index,
      content: row.content,
      segments: row.segments,
      rowStyle: row.rowStyle ?? undefined,
    };
    displayLineCache.set(row, line);
  }
  return line;
}

/**
 * LogViewer - DOM 虚拟化重构版
 *
 * 外层真实滚动容器（spacer 撑高，超大文件压缩高度）+ 内层固定窗口
 * 渲染行。原生 DOM 文本提供选择/复制/中文/字体缩放能力。
 */
export const LogViewer: React.FC<LogViewerProps> = ({
  totalLines,
  visibleLineCount,
  layoutRevision = 0,
  expandedRunCount = 0,
  fileId,
  scrollKey,
  searchQuery,
  searchConfig,
  scrollToIndex,
  highlightedIndex,
  isSearching = false,
  isIndexing = false,
  indexingProgress = 0,
  onLineClick,
  onToggleHiddenRun,
  onDisplayLayoutObserved,
  onAddLayer,
  onVisibleRangeChange,
  onToggleBookmark,
  onUpdateBookmarkComment,
  onSelectedTextChange,
  updateTrigger,
  layers = EMPTY_LAYERS,
  jsonLines = false,
  layerStats = {},
  bookmarks = EMPTY_BOOKMARKS,
  settings,
  resolvedTheme = 'dark',
  watching = false,
  watchStatus,
  rawLineCount,
  showVirtualLineNumbers = true,
  isActive = true,
}) => {
  const [follow, setFollow] = useState(false);
  const [pendingLines, setPendingLines] = useState(0);
  const [tailChanged, setTailChanged] = useState(false);
  const [rebuildMessage, setRebuildMessage] = useState('');
  const committedView = useRef<FileWatchStatus | undefined>(undefined);
  const previousGeometry = useRef({ totalLines, maxScroll: 0 });
  const viewSession = watchStatus?.sessionId;
  const viewRevision = watchStatus?.revision;
  const fetchVersion = useRef('');
  const viewKey = `${fileId}:${viewSession ?? ''}:${viewRevision ?? ''}`;

  const [contextMenu, setContextMenu] = useState<ContextMenuState | null>(null);
  const [commentPopover, setCommentPopover] = useState<CommentPopoverState | null>(null);
  const [expandedJsonLine, setExpandedJsonLine] = useState<number | null>(null);

  // 右键菜单按实际尺寸夹取到视口内，避免靠近右下角时被裁切（与 BookmarkPopover 一致）
  const contextMenuRef = useRef<HTMLDivElement>(null);
  const [contextMenuPosition, setContextMenuPosition] = useState<{
    left: number;
    top: number;
  } | null>(null);

  useLayoutEffect(() => {
    if (!contextMenu) {
      setContextMenuPosition(null);
      return;
    }
    const rect = contextMenuRef.current?.getBoundingClientRect();
    if (!rect) return;
    const maxLeft = Math.max(
      CONTEXT_MENU_VIEWPORT_MARGIN,
      window.innerWidth - rect.width - CONTEXT_MENU_VIEWPORT_MARGIN,
    );
    const maxTop = Math.max(
      CONTEXT_MENU_VIEWPORT_MARGIN,
      window.innerHeight - rect.height - CONTEXT_MENU_VIEWPORT_MARGIN,
    );
    setContextMenuPosition({
      left: Math.min(Math.max(CONTEXT_MENU_VIEWPORT_MARGIN, contextMenu.x), maxLeft),
      top: Math.min(Math.max(CONTEXT_MENU_VIEWPORT_MARGIN, contextMenu.y), maxTop),
    });
    // 菜单打开后聚焦第一项，键盘用户可直接用方向键导航
    contextMenuRef.current?.querySelector<HTMLElement>('[role="menuitem"]')?.focus();
  }, [contextMenu]);

  // 点击菜单外部关闭（菜单自身已 stopPropagation，不会触发此逻辑）；
  // Escape 在捕获阶段拦截，只关闭菜单，不触发全局 Escape（收起查找条/清空搜索）。
  useEffect(() => {
    if (!contextMenu) return;
    const handleMouseDown = (e: MouseEvent) => {
      if (contextMenuRef.current && !contextMenuRef.current.contains(e.target as Node)) {
        setContextMenu(null);
      }
    };
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return;
      e.preventDefault();
      e.stopPropagation();
      setContextMenu(null);
    };
    document.addEventListener('mousedown', handleMouseDown);
    document.addEventListener('keydown', handleKeyDown, true);
    return () => {
      document.removeEventListener('mousedown', handleMouseDown);
      document.removeEventListener('keydown', handleKeyDown, true);
    };
  }, [contextMenu]);

  const [displayRows, setDisplayRows] = useState<Map<number, DisplayRow>>(new Map());
  const lastFetchRef = useRef<{ start: number; end: number }>({ start: -1, end: -1 });
  const pendingFetchRef = useRef<{ start: number; end: number }>({ start: -1, end: -1 });
  const lastGapFetchRef = useRef<{ start: number; end: number }>({ start: -1, end: -1 });
  // 数据版本：管线/文件数据每次变化递增，用于丢弃晚到的旧行拉取响应
  const dataVersionRef = useRef(0);
  const mountedRef = useRef(true);
  const layoutRevisionRef = useRef(layoutRevision);
  layoutRevisionRef.current = layoutRevision;
  const layoutObservedRef = useRef(onDisplayLayoutObserved);
  layoutObservedRef.current = onDisplayLayoutObserved;

  const { LINE_HEIGHT } = LOG_VIEWER;

  const visibleCount = visibleLineCount ?? totalLines;
  // 原始行数（缺省退化为可见行数）：物理行号位数 / 虚拟列折叠判定 / ruler 基准
  const rawCount = rawLineCount ?? Math.max(visibleCount, totalLines);
  const hasHidden = rawCount > visibleCount;
  // 虚拟列仅在有过滤（可见行 < 原始行）且设置开启时展开
  const virtualVisible = (showVirtualLineNumbers ?? true) && hasHidden;
  // gutter 宽度按当前字号计算，字号变化（设置）时随重渲染自动更新
  const fontSize = settings?.fontSize ?? 12;
  const gutterWidth = computeGutterWidth(
    rawCount,
    visibleCount,
    virtualVisible,
    fontSize,
    hasHidden,
  );

  const lineHeight = settings?.lineHeight ?? LINE_HEIGHT;
  // 行高固定的虚拟滚动与多行内容不兼容；在可变行高实现前强制关闭，避免行重叠。
  const wordWrap = false;
  const showWhitespace = settings?.showWhitespace ?? false;
  const showLineNumbers = settings?.showLineNumbers ?? true;
  const showRuler = settings?.showRuler ?? true;
  const theme = resolvedTheme ?? 'dark';
  // 渲染依赖引用稳定：主题未变时 colors 引用不变，React.memo(LogRow) 浅比较可命中
  const colors = useMemo(() => getLogViewerColors(theme as 'dark' | 'light'), [theme]);
  // 图层计划按 layers 引用构建一次，所有可见行共享（避免逐行建 Map/过滤/序列化）
  const layerPlan = useMemo(() => buildLayerPlan(layers, jsonLines), [layers, jsonLines]);

  // === FPS 采集（debugMode 专用）：默认关闭零开销，开启时仅只读测量（rAF 计数） ===
  // 采集结果仅在本组件内以 PerformanceIndicator 呈现（App 层不传 performanceMetrics 给
  // StatusBar，此处直接渲染最小侵入，避免改动 App.tsx）。
  const debugMode = settings?.debugMode ?? false;
  const { metrics, updateCacheStats } = useVirtualScroll({ debugMode, enabled: true });

  // 调试模式性能指示器的缓存计数反映当前已桥接行缓存大小（关闭时零开销不更新）
  useEffect(() => {
    if (!debugMode) return;
    updateCacheStats(displayRows.size);
  }, [displayRows.size, debugMode, updateCacheStats]);

  const fontFamily =
    '"JetBrains Mono", ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace';

  // === 滚动几何/缩放/渲染窗口（useViewerGeometry） ===
  const {
    containerRef,
    scrollTop,
    setScrollTop,
    viewportHeight,
    measureViewport,
    windowStart,
    setWindowStart,
    windowEnd,
    itemCount,
    realTotalHeight,
    virtualTotalHeight,
    useScaling,
    maxPhysicalScroll,
    maxLogicalScroll,
    logicalScrollTop,
    topVisibleLine,
    visibleRows,
    windowBuffer,
    windowSize,
    maxWindowStart,
    desiredWindowStart,
  } = useViewerGeometry({ totalLines, lineHeight, scrollKey });

  const jumpToTail = () => {
    const element = containerRef.current;
    if (!element || !element.clientHeight) return;
    element.scrollTop = maxPhysicalScroll;
    setScrollTop(element.scrollTop);
    setPendingLines(0);
    setTailChanged(false);
  };

  useLayoutEffect(() => {
    const oldGeometry = previousGeometry.current;
    previousGeometry.current = { totalLines, maxScroll: maxPhysicalScroll };
    fetchVersion.current = viewKey;
    if (!watchStatus || watchStatus.state !== 'ready') return;
    const old = committedView.current;
    if (old?.sessionId === watchStatus.sessionId && old.revision === watchStatus.revision) return;
    committedView.current = watchStatus;
    lastFetchRef.current = { start: -1, end: -1 };
    pendingFetchRef.current = { start: -1, end: -1 };
    lastGapFetchRef.current = { start: -1, end: -1 };
    const el = containerRef.current;
    const rebuilt = watchStatus.generation !== (old?.generation ?? 0);
    if (rebuilt) {
      setDisplayRows(new Map());
      if (el && el.clientHeight) {
        el.scrollTop = 0;
        setScrollTop(0);
      }
      setPendingLines(0);
      setTailChanged(false);
      setRebuildMessage(
        watchStatus.change === 'truncate'
          ? '文件已截断'
          : watchStatus.change === 'replace'
            ? '文件已轮转'
            : '文件已重新索引',
      );
      return;
    }
    const added = watchStatus.appendedTotal - (old?.appendedTotal ?? 0);
    const contentChanged =
      watchStatus.rawLineCount !== old?.rawLineCount || watchStatus.size !== old?.size;
    if (!(added > 0 || (old && contentChanged && watchStatus.change === 'append'))) return;
    setRebuildMessage('');
    if (
      follow &&
      el?.clientHeight &&
      totalLines > oldGeometry.totalLines &&
      el.scrollTop >= oldGeometry.maxScroll - 1
    ) {
      jumpToTail();
    } else {
      setPendingLines((count) => count + added);
      setTailChanged(added === 0);
    }
  });

  const prevFileIdRef = useRef<string | null | undefined>(undefined);

  // fileId/scrollKey 变化时重建行缓存并维持滚动位置。
  // - 首次挂载：有历史进度则恢复（跨重挂载保持位置），否则顶部。
  // - fileId 变化（同一面板，同一 uri，如工作区恢复换了 id）：保留当前滚动位置，
  //   只重建行缓存，从 store 读回并连续几帧重新断言。
  useEffect(() => {
    const isFirst = prevFileIdRef.current === undefined;
    prevFileIdRef.current = fileId;
    if (isFirst) {
      const restoreTop = readScrollPosition(scrollKey) ?? 0;
      setDisplayRows(new Map());
      lastFetchRef.current = { start: -1, end: -1 };
      setWindowStart(0);
      setScrollTop(restoreTop);
      if (containerRef.current) containerRef.current.scrollTop = restoreTop;
    } else {
      const keepTop = readScrollPosition(scrollKey) ?? containerRef.current?.scrollTop ?? 0;
      setDisplayRows(new Map());
      lastFetchRef.current = { start: -1, end: -1 };
      setWindowStart(0);
      if (keepTop > 0) {
        let frames = 0;
        const reassert = () => {
          if (containerRef.current && containerRef.current.scrollTop === 0 && keepTop > 0) {
            containerRef.current.scrollTop = keepTop;
            setScrollTop(keepTop);
          }
          if (++frames < 3) requestAnimationFrame(reassert);
        };
        requestAnimationFrame(reassert);
      }
    }
    // dockview 面板切换/新文件时强制重新测量 viewport，避免空白
    requestAnimationFrame(measureViewport);
  }, [fileId, scrollKey, measureViewport, setScrollTop, setWindowStart]);

  // 卸载时保存滚动位置，供重挂载恢复
  useEffect(() => {
    return () => {
      if (scrollKey) {
        const el = containerRef.current;
        if (el) rememberScrollPosition(scrollKey, el.scrollTop);
      }
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // 数据变化（管线重跑/重索引）递增版本并重置拉取标记，强制按新版本重拉；
  // 不在此清空 displayRows，否则切 tab（syncAll→pipelineFinished→updateTrigger）
  // 会造成占位闪烁。旧版本在途响应由 dataVersionRef 校验后丢弃。
  useEffect(() => {
    dataVersionRef.current += 1;
    lastFetchRef.current = { start: -1, end: -1 };
    pendingFetchRef.current = { start: -1, end: -1 };
    lastGapFetchRef.current = { start: -1, end: -1 };
  }, [updateTrigger, viewKey]);

  // 显示布局变化：只有展开段数量变化（折叠/展开/全部折叠）才使显示行索引重排，
  // 需要清空按索引缓存的行；普通计划刷新保留旧行避免占位闪烁（由 updateTrigger 重新拉取覆盖）。
  const lastLayoutRevisionRef = useRef(layoutRevision);
  const lastExpandedRunCountRef = useRef(expandedRunCount);
  useEffect(() => {
    const revisionChanged = lastLayoutRevisionRef.current !== layoutRevision;
    const expansionChanged = lastExpandedRunCountRef.current !== expandedRunCount;
    if (!revisionChanged && !expansionChanged) return;
    lastLayoutRevisionRef.current = layoutRevision;
    lastExpandedRunCountRef.current = expandedRunCount;
    dataVersionRef.current += 1;
    lastFetchRef.current = { start: -1, end: -1 };
    pendingFetchRef.current = { start: -1, end: -1 };
    lastGapFetchRef.current = { start: -1, end: -1 };
    if (expansionChanged) {
      setDisplayRows(new Map());
    }
  }, [layoutRevision, expandedRunCount]);

  // 读取失败/空响应（含瞬态 stale）时自动重试，避免大文件切换布局后永久空白。
  const [retryNonce, setRetryNonce] = useState(0);
  const retryTimerRef = useRef<number | null>(null);
  const scheduleRetry = useCallback(() => {
    if (retryTimerRef.current !== null) return;
    retryTimerRef.current = window.setTimeout(() => {
      retryTimerRef.current = null;
      if (mountedRef.current) setRetryNonce((value) => value + 1);
    }, 200);
  }, []);
  useEffect(
    () => () => {
      if (retryTimerRef.current !== null) {
        clearTimeout(retryTimerRef.current);
        retryTimerRef.current = null;
      }
    },
    [],
  );

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  // === 按需拉取行数据（静态对称预取 + 在途不取消） ===
  const fetchStart = windowStart;
  const fetchEnd = windowEnd;

  // VITE_DEBUG 门控：关闭时零开销（O(1) 判断，不拼接字符串）
  const _isDebug = isDebugEnabled();
  // Viewport 探针（D 视口失步）：仅 DEBUG 开启时输出，避免热路径拼接
  useEffect(() => {
    if (!_isDebug) return;
    const ratio = maxPhysicalScroll > 0 ? maxLogicalScroll / maxPhysicalScroll : 0;
    logger.debug(
      'Viewport',
      `ws=[${windowStart},${windowEnd}) desired=${desiredWindowStart} topVisible=${topVisibleLine} logical=${Math.round(logicalScrollTop)} physical=${Math.round(scrollTop)} vpH=${viewportHeight} scaling=${useScaling} ratio=${ratio.toFixed(2)} itemCount=${itemCount}`,
    );
  }, [
    windowStart,
    windowEnd,
    desiredWindowStart,
    topVisibleLine,
    logicalScrollTop,
    scrollTop,
    viewportHeight,
    useScaling,
    maxLogicalScroll,
    maxPhysicalScroll,
    itemCount,
  ]);

  useEffect(() => {
    if (!fileId || totalLines === 0) return;
    const { start, end } = computePrefetchRange(
      windowStart,
      windowSize,
      LOG_VIEWER.PREFETCH_BUFFER,
      totalLines,
    );
    if (start >= end) return;
    if (start === lastFetchRef.current.start && end === lastFetchRef.current.end) return;
    if (start === pendingFetchRef.current.start && end === pendingFetchRef.current.end) return;
    pendingFetchRef.current = { start, end };
    const expected = end - start;
    const t0 = performance.now();
    const trigger = 'window';
    const requestVersion = dataVersionRef.current;

    (async () => {
      try {
        const result = await readDisplayRows(
          fileId,
          start,
          end - start,
          viewSession,
          viewRevision,
          layoutRevisionRef.current,
        );
        if (
          !mountedRef.current ||
          fetchVersion.current !== viewKey ||
          dataVersionRef.current !== requestVersion
        )
          return;
        if (!result) {
          lastFetchRef.current = { start: -1, end: -1 };
          pendingFetchRef.current = { start: -1, end: -1 };
          scheduleRetry();
          return;
        }
        if (result.layout.layoutRevision !== layoutRevisionRef.current) {
          // 宿主布局已更新：通知上层同步布局，本次响应按旧布局丢弃
          lastFetchRef.current = { start: -1, end: -1 };
          pendingFetchRef.current = { start: -1, end: -1 };
          const observer = layoutObservedRef.current;
          if (observer) observer(result.layout);
          else scheduleRetry();
          return;
        }
        const lines = result.rows;
        const ok = isCompleteLineWindow(lines, expected);
        if (ok) {
          lastFetchRef.current = { start, end };
        } else {
          // 失败/空响应/长度不足/含 null 均不标记，允许对账重试
          lastFetchRef.current = { start: -1, end: -1 };
          pendingFetchRef.current = { start: -1, end: -1 };
        }
        if (_isDebug) {
          const ms = Math.round(performance.now() - t0);
          logger.debug(
            'Fetch',
            `range=[${start},${end}) rows=${lines.length} expected=${expected} ms=${ms} fileId=${fileId} window=[${windowStart},${windowEnd}) trigger=${trigger} ok=${ok}`,
          );
        }
        if (_isDebug) {
          const added = lines.filter((line) => line != null).length;
          if (added !== lines.length) {
            logger.debug('Fetch', `nullSkipped=${lines.length - added} range=[${start},${end})`);
          }
        }
        if (ok || lines.some((line) => line != null)) {
          setDisplayRows((prev) =>
            applyLineWindow(
              prev,
              lines,
              start,
              Math.floor((start + end) / 2),
              LOG_VIEWER.MAX_CACHED_LINES,
              LOG_VIEWER.CACHE_CLEAR_DISTANCE,
            ),
          );
        }
      } catch (e) {
        if (dataVersionRef.current !== requestVersion) return;
        if (_isDebug) {
          const ms = Math.round(performance.now() - t0);
          logger.debug(
            'Fetch',
            `range=[${start},${end}) rows=0 expected=${expected} ms=${ms} fileId=${fileId} window=[${windowStart},${windowEnd}) trigger=${trigger} error=${String(e)}`,
          );
        }
        lastFetchRef.current = { start: -1, end: -1 };
        pendingFetchRef.current = { start: -1, end: -1 };
        logger.error('LogViewer', 'Failed to fetch display rows:', e);
        scheduleRetry();
      }
    })();
  }, [
    windowStart,
    windowSize,
    fileId,
    totalLines,
    layoutRevision,
    updateTrigger,
    viewKey,
    viewSession,
    viewRevision,
    retryNonce,
    scheduleRetry,
  ]);

  // D2：渲染窗口覆盖对账——校验 [windowStart, windowEnd) 是否全部命中缓存，缺口子区间合并补拉
  useEffect(() => {
    if (!fileId || totalLines === 0) return;
    const gaps = computeMissingRanges(displayRows, windowStart, windowEnd);
    if (gaps.length === 0) {
      lastGapFetchRef.current = { start: -1, end: -1 };
      return;
    }
    if (_isDebug) {
      logger.debug(
        'Reconcile',
        `window=[${windowStart},${windowEnd}) gaps=${JSON.stringify(gaps)} bridgedSize=${displayRows.size}`,
      );
    }
    // 去重：与上次补拉区间相同则跳过
    const first = gaps[0];
    // 合并所有缺口为一个区间进行补拉（若中间有已缓存岛屿，后端返回会含已缓存但前端会去重，成本可接受）
    // 为减少无效拉取，优先拉第一个缺口
    const gapStart = first.start;
    const gapEnd = first.end;
    if (gapStart === lastGapFetchRef.current.start && gapEnd === lastGapFetchRef.current.end)
      return;
    // 若主预取已在途且覆盖该缺口，跳过对账补拉（避免与主 fetch 重复，见日志双 fetch 问题）
    if (
      pendingFetchRef.current.start !== -1 &&
      gapStart >= pendingFetchRef.current.start &&
      gapEnd <= pendingFetchRef.current.end
    )
      return;
    lastGapFetchRef.current = { start: gapStart, end: gapEnd };
    const t0 = performance.now();
    const requestVersion = dataVersionRef.current;
    (async () => {
      try {
        const result = await readDisplayRows(
          fileId,
          gapStart,
          gapEnd - gapStart,
          viewSession,
          viewRevision,
          layoutRevisionRef.current,
        );
        if (
          !mountedRef.current ||
          fetchVersion.current !== viewKey ||
          dataVersionRef.current !== requestVersion
        )
          return;
        if (!result) {
          lastGapFetchRef.current = { start: -1, end: -1 };
          scheduleRetry();
          return;
        }
        if (result.layout.layoutRevision !== layoutRevisionRef.current) {
          lastGapFetchRef.current = { start: -1, end: -1 };
          const observer = layoutObservedRef.current;
          if (observer) observer(result.layout);
          else scheduleRetry();
          return;
        }
        const lines = result.rows;
        if (_isDebug) {
          const ms = Math.round(performance.now() - t0);
          logger.debug(
            'Fetch',
            `range=[${gapStart},${gapEnd}) rows=${lines.length} expected=${gapEnd - gapStart} ms=${ms} fileId=${fileId} window=[${windowStart},${windowEnd}) trigger=reconcile ok=${lines.length === gapEnd - gapStart && !lines.some((l) => l == null)}`,
          );
        }
        if (lines.some((line) => line != null)) {
          setDisplayRows((prev) =>
            applyLineWindow(
              prev,
              lines,
              gapStart,
              Math.floor((gapStart + gapEnd) / 2),
              LOG_VIEWER.MAX_CACHED_LINES,
              LOG_VIEWER.CACHE_CLEAR_DISTANCE,
            ),
          );
        }
      } catch (e) {
        if (dataVersionRef.current !== requestVersion) return;
        // 允许下次对账重试
        lastGapFetchRef.current = { start: -1, end: -1 };
        logger.error('LogViewer', 'Failed to reconcile gaps:', e);
        scheduleRetry();
      }
    })();
  }, [
    displayRows,
    windowStart,
    windowEnd,
    fileId,
    totalLines,
    layoutRevision,
    viewKey,
    viewSession,
    viewRevision,
    retryNonce,
    scheduleRetry,
  ]);

  // === 可视范围上报 ===
  useEffect(() => {
    onVisibleRangeChange?.(fetchStart, fetchEnd);
  }, [fetchStart, fetchEnd, onVisibleRangeChange]);

  // === 外部 scrollToIndex 定位（对齐 VS Code：安全区外完整可见时不滚动，否则居中） ===
  useEffect(() => {
    if (scrollToIndex !== null && scrollToIndex !== undefined && containerRef.current) {
      const top = computeRevealScrollTop(
        topVisibleLine,
        visibleRows,
        viewportHeight,
        lineHeight,
        scrollToIndex,
        maxLogicalScroll,
        maxPhysicalScroll,
        useScaling,
      );
      if (top !== null) {
        containerRef.current.scrollTo({ top, behavior: 'auto' });
      }
    }
  }, [
    scrollToIndex,
    totalLines,
    viewportHeight,
    useScaling,
    maxLogicalScroll,
    maxPhysicalScroll,
    lineHeight,
    topVisibleLine,
    visibleRows,
  ]);

  // === 原生选择：仅激活面板向父组件报告选中文本，失活/卸载时清空 ===
  useEffect(() => {
    if (!onSelectedTextChange) return;
    if (!isActive) {
      onSelectedTextChange('');
      return;
    }
    const handleSelection = () => {
      const sel = window.getSelection();
      const text = sel ? sel.toString() : '';
      onSelectedTextChange(text.trim());
    };
    document.addEventListener('selectionchange', handleSelection);
    window.addEventListener('mouseup', handleSelection);
    return () => {
      document.removeEventListener('selectionchange', handleSelection);
      window.removeEventListener('mouseup', handleSelection);
      onSelectedTextChange('');
    };
  }, [isActive, onSelectedTextChange]);

  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      // Ctrl+G 跳转行号由 App 级统一处理（useUIState → AppOverlays），
      // 此处不再监听，避免双实例与内嵌 widget autofocus 引发的滚动归零
      const isMac = navigator.platform.toUpperCase().indexOf('MAC') >= 0;
      const modifier = isMac ? e.metaKey : e.ctrlKey;

      // Ctrl+A 全选当前可视文本（虚拟化下仅可视区可原生选中）
      if (e.key === 'a' && modifier) {
        e.preventDefault();
        const sel = window.getSelection();
        if (sel && containerRef.current) {
          const range = document.createRange();
          range.selectNodeContents(containerRef.current);
          sel.removeAllRanges();
          sel.addRange(range);
        }
        return;
      }

      // Ctrl+Enter 跳转选中行（高亮行）
      if (e.key === 'Enter' && modifier && highlightedIndex != null) {
        e.preventDefault();
        const row = displayRows.get(highlightedIndex);
        onLineClick?.(highlightedIndex, row?.kind === 'line' ? row.index : undefined);
        return;
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [displayRows, highlightedIndex, onLineClick]);

  // === context menu ===
  const handleContextMenu = (e: React.MouseEvent) => {
    e.preventDefault();
    if ((e.target as HTMLElement).closest('.log-fold-placeholder')) return;
    const lineEl = (e.target as HTMLElement).closest('[data-log-index]') as HTMLElement | null;
    const index = lineEl ? Number(lineEl.dataset.logIndex) : null;
    const sel = window.getSelection();
    const selectedText = sel ? sel.toString().trim() : '';
    const row = index !== null ? displayRows.get(index) : undefined;
    const line = row?.kind === 'line' ? row : undefined;
    // 行操作必须以已解析的日志行（含物理行号）为前提；骨架行/空白区域仅在有选区时提供选区操作，
    // 禁止把可视索引兜底当物理行号写入书签。
    if (!line && !selectedText) return;
    setContextMenu({
      x: e.clientX,
      y: e.clientY,
      text: selectedText,
      lineContent: line?.content ?? '',
      lineIndex: line && index !== null ? index : undefined,
    });
  };

  // === gutter 点击切换书签 / 内容点击选中行 ===
  const handleRowClick = (e: React.MouseEvent) => {
    if ((e.target as HTMLElement).closest('[data-fold-action]')) return;
    const rowEl = (e.target as HTMLElement).closest('[data-log-index]') as HTMLElement | null;
    const gutterEl = (e.target as HTMLElement).closest('.log-row-gutter');
    if (!rowEl) return;
    const index = Number(rowEl.dataset.logIndex);
    const row = displayRows.get(index);
    const physical = row?.kind === 'line' ? row.index : undefined;
    if (gutterEl) {
      // 折叠列的空白区域不触发书签切换（折叠按钮自身已 stopPropagation）
      if ((e.target as HTMLElement).closest('.gutter-fold')) return;
      // 骨架行尚未解析物理行号时不触碰书签，避免写入错误行
      if (physical === undefined) return;
      const phys = physical;
      // 书签已有，点左侧打开评论；否则切换书签（均锚定物理行号）
      const comment = bookmarks[phys];
      if (comment !== undefined) {
        const rect = containerRef.current!.getBoundingClientRect();
        setCommentPopover({
          x: rect.left + gutterWidth,
          y: e.clientY,
          lineIndex: phys,
          comment: comment || '',
        });
      } else {
        onToggleBookmark?.(phys);
      }
      return;
    }
    onLineClick?.(index, physical);
  };

  // 右键菜单键盘导航：Tab/Shift+Tab 在菜单内循环聚焦，↑/↓ 循环移动，Home/End 跳到首/末项
  const handleContextMenuKeyDown = (e: React.KeyboardEvent) => {
    if (trapTabFocus(e, contextMenuRef.current)) return;
    if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(e.key)) return;
    const items = Array.from(
      contextMenuRef.current?.querySelectorAll<HTMLElement>('[role="menuitem"]') ?? [],
    );
    if (items.length === 0) return;
    e.preventDefault();
    const current = items.indexOf(document.activeElement as HTMLElement);
    let next = current;
    if (e.key === 'ArrowDown') {
      next = current < 0 ? 0 : (current + 1) % items.length;
    } else if (e.key === 'ArrowUp') {
      next = current < 0 ? items.length - 1 : (current - 1 + items.length) % items.length;
    } else if (e.key === 'Home') {
      next = 0;
    } else if (e.key === 'End') {
      next = items.length - 1;
    }
    items[next]?.focus();
  };

  const handleDoubleClick = (e: React.MouseEvent) => {
    // 浏览器原生双击选词，这里不需要额外逻辑
    const rowEl = (e.target as HTMLElement).closest('[data-log-index]') as HTMLElement | null;
    if (rowEl) {
      const index = Number(rowEl.dataset.logIndex);
      const row = displayRows.get(index);
      onLineClick?.(index, row?.kind === 'line' ? row.index : undefined);
    }
  };

  const handleToggleFold = useCallback(
    (runStart: number, expanded: boolean) => {
      void onToggleHiddenRun?.(runStart, expanded);
    },
    [onToggleHiddenRun],
  );
  const handleExpandHiddenRun = useCallback(
    (runStart: number) => {
      void onToggleHiddenRun?.(runStart, true);
    },
    [onToggleHiddenRun],
  );

  // === 渲染 ===
  const isContentReady = fileId && totalLines > 0 && viewportHeight > 0;
  const isEmptyView = !!fileId && totalLines === 0 && !isSearching;
  const showLoading = fileId && !isContentReady;

  // 仅在确实存在图层/书签标记时显示 Overview Ruler；无标记时不渲染空竖条，
  // 避免与自绘滚动条并列成“两个进度条”。
  const hasRulerMarkers = useMemo(() => {
    if (!showRuler || totalLines <= 0) return false;
    if (Object.keys(bookmarks).length > 0) return true;
    return Object.values(layerStats).some((stats: any) =>
      Boolean(stats?.distribution?.some((value: number) => value > 0)),
    );
  }, [showRuler, totalLines, bookmarks, layerStats]);

  const handleScrollbarScrollTo = useCallback(
    (position: number) => {
      const el = containerRef.current;
      if (!el) return;
      const next = Math.max(0, Math.min(position, maxPhysicalScroll));
      if (Math.abs(el.scrollTop - next) < 0.5) return;
      el.scrollTop = next;
    },
    [containerRef, maxPhysicalScroll],
  );

  return (
    <div className="flex-1 relative min-w-0 min-h-0 flex">
      <div className="relative flex-1 min-w-0 min-h-0">
        {watching && isActive && (
          <div className="absolute bottom-3 right-3 z-20 flex items-center gap-2 rounded-md border border-theme-default bg-theme-surface px-2 py-1 text-xs text-theme-primary shadow-md">
            <span role="status">
              {watchStatus?.state === 'unavailable'
                ? '暂无法更新 · 保留上次结果'
                : !watchStatus || watchStatus.state === 'updating'
                  ? '更新中'
                  : pendingLines > 0
                    ? `新增 ${pendingLines.toLocaleString()} 行（原始日志）`
                    : tailChanged
                      ? '末行已更新'
                      : rebuildMessage || '监视中 · 已同步'}
            </span>
            <button
              type="button"
              aria-pressed={follow}
              onClick={() => setFollow((value) => !value)}
              className="cursor-pointer rounded px-2 py-1 hover:bg-theme-base focus-visible:outline focus-visible:outline-2"
            >
              自动跟随{follow ? '：开' : '：关'}
            </button>
            {visibleCount > 0 && pendingLines > 0 && (
              <button
                type="button"
                onClick={jumpToTail}
                className="cursor-pointer rounded px-2 py-1 hover:bg-theme-base focus-visible:outline focus-visible:outline-2"
              >
                回到末尾
              </button>
            )}
          </div>
        )}
        <div
          ref={containerRef}
          data-logviewer="true"
          tabIndex={-1}
          className="h-full w-full overflow-auto relative log-viewer-scroller select-text"
          style={{ backgroundColor: colors.BACKGROUND, overflowAnchor: 'none' }}
          onContextMenu={handleContextMenu}
          onClick={handleRowClick}
          onDoubleClick={handleDoubleClick}
        >
          {/* 滚动 spacer：撑起滚动高度 */}
          <div style={{ height: virtualTotalHeight, width: 1, pointerEvents: 'none' }} />

          {/* 加载状态 */}
          {showLoading && (
            <div
              className="absolute top-0 left-0 flex items-center justify-center text-theme-muted text-sm"
              style={{ height: viewportHeight || 400, width: '100%' }}
            >
              {isIndexing ? (
                <>
                  {FILE_LOADING_MESSAGE}... {Math.round(indexingProgress)}%
                </>
              ) : isSearching ? (
                <>
                  {SEARCHING_MESSAGE}... {totalLines.toLocaleString()} 行待处理
                </>
              ) : (
                <>{isEmptyView ? '没有可见的日志行' : '正在加载日志行...'}</>
              )}
            </div>
          )}

          {/* 内容视口：父层随物理 scrollTop 平移并裁剪到视口高度，避免变换后的内容撑大 scrollHeight；
            内层行容器按逻辑窗口偏移连续对齐（见 computeViewportTranslateY） */}
          {isContentReady && (
            <div
              className="absolute top-0 left-0"
              style={{
                top: scrollTop,
                height: viewportHeight,
                width: 'max-content',
                minWidth: '100%',
                overflow: 'clip',
              }}
            >
              <ErrorBoundary>
                <div
                  style={{
                    transform: `translateY(${computeViewportTranslateY(windowStart, lineHeight, logicalScrollTop)}px)`,
                    height: itemCount * lineHeight,
                    width: '100%',
                    willChange: 'transform',
                  }}
                >
                  {Array.from({ length: itemCount }, (_, i) => {
                    const displayIndex = windowStart + i;
                    const row = displayRows.get(displayIndex);
                    if (row?.kind === 'fold_placeholder') {
                      return (
                        <FoldPlaceholderRow
                          key={displayIndex}
                          runStart={row.runStart}
                          runLen={row.runLen}
                          displayIndex={displayIndex}
                          lineHeight={lineHeight}
                          gutterWidth={gutterWidth}
                          showLineNumbers={showLineNumbers}
                          showVirtualLineNumbers={showVirtualLineNumbers}
                          fontSize={fontSize}
                          fontFamily={fontFamily}
                          rawLineCount={rawCount}
                          visibleLineCount={visibleCount}
                          colors={colors}
                          onExpand={handleExpandHiddenRun}
                        />
                      );
                    }
                    const line = row?.kind === 'line' ? toLogLine(row) : undefined;
                    const foldControl = row?.kind === 'line' ? (row.fold ?? null) : null;
                    return (
                      <LogRow
                        key={displayIndex}
                        index={displayIndex}
                        line={line}
                        visualIndex={row?.kind === 'line' ? (row.visualIndex ?? null) : undefined}
                        hiddenContext={row?.kind === 'line' && row.hidden}
                        foldControl={foldControl}
                        onToggleFold={handleToggleFold}
                        layerPlan={layerPlan}
                        bookmarks={bookmarks}
                        colors={colors}
                        lineHeight={lineHeight}
                        gutterWidth={gutterWidth}
                        showLineNumbers={showLineNumbers}
                        showWhitespace={showWhitespace}
                        fontSize={fontSize}
                        isHighlighted={highlightedIndex === displayIndex}
                        wordWrap={wordWrap}
                        fontFamily={fontFamily}
                        searchQuery={searchQuery}
                        searchConfig={searchConfig}
                        rawLineCount={rawCount}
                        totalLines={visibleCount}
                        showVirtualLineNumbers={showVirtualLineNumbers}
                      />
                    );
                  })}
                </div>
              </ErrorBoundary>
            </div>
          )}

          {/* FPS/内存调试指示器（仅 debugMode）：sticky 固定于视口右下角，不随内容滚动 */}
          {debugMode && (
            <div className="sticky bottom-2 z-20 flex justify-end pointer-events-none">
              <PerformanceIndicator metrics={metrics} visible={true} />
            </div>
          )}

          <LogViewerOverlays
            contextMenu={contextMenu}
            contextMenuPosition={contextMenuPosition}
            contextMenuRef={contextMenuRef}
            fallbackFocusRef={containerRef}
            onContextMenuKeyDown={handleContextMenuKeyDown}
            onCloseContextMenu={() => setContextMenu(null)}
            onExpandJson={setExpandedJsonLine}
            onAddLayer={onAddLayer}
            onToggleBookmark={onToggleBookmark}
            onUpdateBookmarkComment={onUpdateBookmarkComment}
            displayRows={displayRows}
            commentPopover={commentPopover}
            onCloseComment={() => setCommentPopover(null)}
            expandedJsonLine={expandedJsonLine}
            onCloseJson={() => setExpandedJsonLine(null)}
          />

          <div role="status" aria-live="polite" aria-atomic="true" className="sr-only">
            {totalLines > 0 &&
              `日志视图，共 ${visibleCount.toLocaleString()} 行。当前显示第 ${windowStart + 1} 到 ${windowEnd} 行`}
          </div>
        </div>
      </div>

      {/* Overview Ruler（仅在有标记时显示，独立列不覆盖滚动条；滚动位置由自绘滚动条表达） */}
      {hasRulerMarkers && (
        <div
          className="shrink-0 self-start relative"
          data-log-ruler="true"
          style={{
            width: LOG_VIEWER.RULER_WIDTH,
            height: viewportHeight,
            backgroundColor: colors.RULER,
            pointerEvents: 'none',
            overflow: 'hidden',
          }}
        >
          {Object.entries(layerStats).map(([id, stats]: [string, any]) => {
            const color = id === 'search' ? colors.SEARCH_HIGHLIGHT : colors.LAYER_HIGHLIGHT;
            return (stats.distribution || []).map((v: number, idx: number) => {
              if (v <= 0) return null;
              const h = Math.max(2, v * (viewportHeight / 20));
              return (
                <div
                  key={`${id}-${idx}`}
                  style={{
                    position: 'absolute',
                    left: 2,
                    top: idx * (viewportHeight / 20),
                    height: h,
                    width: 8,
                    backgroundColor: color,
                    opacity: 0.5,
                  }}
                />
              );
            });
          })}
          {Object.keys(bookmarks).map((idx) => {
            // 书签锚定物理行号：ruler 位置以原始行数为基准
            const yPos = (Number(idx) / Math.max(1, rawCount)) * viewportHeight;
            return (
              <div
                key={`bm-${idx}`}
                style={{
                  position: 'absolute',
                  left: 0,
                  top: yPos,
                  height: 2,
                  width: 12,
                  backgroundColor: colors.BOOKMARK_INDICATOR,
                }}
              />
            );
          })}
        </div>
      )}

      {/* 自绘纵向滚动条（原生滑块最小长度无法控制；Chromium 隐藏原生纵向，Firefox 回退原生） */}
      {maxPhysicalScroll > 0 && viewportHeight > 0 && (
        <VirtualScrollbar
          trackSize={viewportHeight}
          scrollSize={virtualTotalHeight}
          scrollPosition={scrollTop}
          onScrollTo={handleScrollbarScrollTo}
        />
      )}
    </div>
  );
};
