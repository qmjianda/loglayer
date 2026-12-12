import React, { useRef, useState, useEffect, useLayoutEffect, useCallback, useMemo } from 'react';
import type { FileWatchStatus } from '../hooks/useFileWatch';
import { createPortal } from 'react-dom';
import { LogLine, LogLayer, LayerType } from '../types';
import { readProcessedLines } from '../bridge_client';
import { BookmarkPopover } from './BookmarkPopover';
import { ErrorBoundary } from './ErrorBoundary';
import { JsonTreeView } from './JsonTreeView';
import { LOG_VIEWER, computeGutterWidth } from '../constants';
import { getLogViewerColors } from '../theme';
import { AppSettings } from '../hooks/useSettings';
import { detectJson } from '../utils/jsonTree';
import { LogRow } from './logViewer/LogRow';
import { HighlightColorMenu } from './logViewer/HighlightColorMenu';
import { computeRevealScrollTop } from '../utils/revealScroll';
import { computePrefetchRange, computeMissingRanges } from '../utils/prefetchRange';
import { wheelDeltaToLogicalPx } from '../utils/wheelDelta';
import { computeViewportTranslateY } from '../utils/viewportTranslate';
import { useVirtualScroll } from '../hooks/useVirtualScroll';
import { PerformanceIndicator } from './PerformanceIndicator';
import { FILE_LOADING_MESSAGE, SEARCHING_MESSAGE } from '../constants/statusMessages';
import { copyTextWithFeedback } from '../utils/clipboard';

interface LogViewerProps {
  totalLines: number;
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
  onLineClick?: (index: number) => void;
  onAddLayer?: (type: LayerType, config?: any) => void;
  onVisibleRangeChange?: (startIndex: number, endIndex: number) => void;
  onToggleBookmark?: (lineIndex: number) => void;
  onUpdateBookmarkComment?: (lineIndex: number, comment: string) => void;
  onSelectedTextChange?: (text: string) => void;
  updateTrigger?: number;
  /** 当前文件的图层列表（前端渲染器按此计算图层高亮/行样式，替代后端逐行计算） */
  layers?: LogLayer[];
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

// 浏览器滚动容器安全高度上限（Chrome ~33.5M px），留余量
const MAX_SCROLL_HEIGHT = 30_000_000;

// 右键菜单与视口边缘的最小间距（与 BookmarkPopover 一致）
const CONTEXT_MENU_VIEWPORT_MARGIN = 8;

// 滚动位置持久化：key 为稳定文件标识（uri）。LogViewer 因 fileId 变化/面板重建
// 而重挂载时，恢复此前进度，避免"每次切 tab / 加书签就跳回首行"。
const LOGVIEWER_SCROLL_STORE = new Map<string, { scrollTop: number }>();
const LOGVIEWER_SCROLL_STORE_LIMIT = 256;

function rememberScrollPosition(key: string | undefined, scrollTop: number) {
  if (!key) return;
  // 长期打开大量文件时保持有界；Map 的插入顺序即 LRU 顺序。
  LOGVIEWER_SCROLL_STORE.delete(key);
  LOGVIEWER_SCROLL_STORE.set(key, { scrollTop });
  while (LOGVIEWER_SCROLL_STORE.size > LOGVIEWER_SCROLL_STORE_LIMIT) {
    const oldest = LOGVIEWER_SCROLL_STORE.keys().next().value;
    if (oldest === undefined) break;
    LOGVIEWER_SCROLL_STORE.delete(oldest);
  }
}

// 渲染依赖引用稳定（React.memo 生效前提）：默认空配置用 module 级冻结常量，
// 重渲染间引用恒定，避免「未配置图层/书签」时每次新建对象导致 LogRow 浅比较失效。
const EMPTY_LAYERS: LogLayer[] = [];
Object.freeze(EMPTY_LAYERS);
const EMPTY_BOOKMARKS: Record<number, string> = {};
Object.freeze(EMPTY_BOOKMARKS);

/**
 * LogViewer - DOM 虚拟化重构版
 *
 * 外层真实滚动容器（spacer 撑高，超大文件压缩高度）+ 内层 react-virtuoso
 * 渲染窗口行。原生 DOM 文本提供选择/复制/中文/字体缩放能力。
 */
export const LogViewer: React.FC<LogViewerProps> = ({
  totalLines,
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
  onAddLayer,
  onVisibleRangeChange,
  onToggleBookmark,
  onUpdateBookmarkComment,
  onSelectedTextChange,
  updateTrigger,
  layers = EMPTY_LAYERS,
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
  const containerRef = useRef<HTMLDivElement>(null);
  const viewportHeightRef = useRef(0);

  const [scrollTop, setScrollTop] = useState(0);
  const [viewportHeight, setViewportHeight] = useState(0);
  const [viewportWidth, setViewportWidth] = useState(0);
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

  // 同步 viewportHeight 到 ref，供原生 scroll 监听读取
  useEffect(() => {
    viewportHeightRef.current = viewportHeight;
  }, [viewportHeight]);

  const [contextMenu, setContextMenu] = useState<{
    x: number;
    y: number;
    text: string;
    lineContent?: string;
    lineIndex?: number;
  } | null>(null);
  const [commentPopover, setCommentPopover] = useState<{
    x: number;
    y: number;
    lineIndex: number;
    comment: string;
  } | null>(null);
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

  // 当前渲染窗口（逻辑行区间）
  const [windowStart, setWindowStart] = useState(0);

  const [bridgedLines, setBridgedLines] = useState<Map<number, LogLine | string>>(new Map());
  const lastFetchRef = useRef<{ start: number; end: number }>({ start: -1, end: -1 });
  const pendingFetchRef = useRef<{ start: number; end: number }>({ start: -1, end: -1 });
  const lastGapFetchRef = useRef<{ start: number; end: number }>({ start: -1, end: -1 });
  // 数据版本：管线/文件数据每次变化递增，用于丢弃晚到的旧行拉取响应
  const dataVersionRef = useRef(0);
  const mountedRef = useRef(true);

  const { LINE_HEIGHT, SCROLL_MARGIN } = LOG_VIEWER;

  // 原始行数（缺省退化为可见行数）：物理行号位数 / 虚拟列折叠判定 / ruler 基准
  const rawCount = rawLineCount ?? totalLines;
  // 虚拟列仅在有过滤（可见行 < 原始行）且设置开启时展开
  const virtualVisible = (showVirtualLineNumbers ?? true) && rawCount > totalLines;
  // gutter 宽度按当前字号计算，字号变化（设置）时随重渲染自动更新
  const fontSize = settings?.fontSize ?? 12;
  const gutterWidth = computeGutterWidth(rawCount, totalLines, virtualVisible, fontSize);

  const lineHeight = settings?.lineHeight ?? LINE_HEIGHT;
  // 行高固定的虚拟滚动与多行内容不兼容；在可变行高实现前强制关闭，避免行重叠。
  const wordWrap = false;
  const showWhitespace = settings?.showWhitespace ?? false;
  const showLineNumbers = settings?.showLineNumbers ?? true;
  const showRuler = settings?.showRuler ?? true;
  const theme = resolvedTheme ?? 'dark';
  // 渲染依赖引用稳定：主题未变时 colors 引用不变，React.memo(LogRow) 浅比较可命中
  const colors = useMemo(() => getLogViewerColors(theme as 'dark' | 'light'), [theme]);

  // === FPS 采集（debugMode 专用）：默认关闭零开销，开启时仅只读测量（rAF 计数） ===
  // 采集结果仅在本组件内以 PerformanceIndicator 呈现（App 层不传 performanceMetrics 给
  // StatusBar，此处直接渲染最小侵入，避免改动 App.tsx）。
  const debugMode = settings?.debugMode ?? false;
  const { metrics } = useVirtualScroll({ debugMode, enabled: true });

  const fontFamily =
    '"JetBrains Mono", ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace';

  // === 滚动缩放（亿行支持，仅非 wordWrap 固定行高模式生效） ===
  const realTotalHeight = totalLines * lineHeight;
  const useScaling = realTotalHeight > MAX_SCROLL_HEIGHT;
  // spacer 高度：缩放时用上限，非缩放时至少覆盖视口（避免短文件出现假滚动条）
  const scaledHeight = useScaling ? MAX_SCROLL_HEIGHT : realTotalHeight;
  const virtualTotalHeight =
    Math.max(viewportHeight, scaledHeight) + (scaledHeight > viewportHeight ? SCROLL_MARGIN : 0);

  // 物理 scrollTop → 逻辑 scrollTop
  const maxPhysicalScroll = Math.max(0, virtualTotalHeight - viewportHeight);
  const maxLogicalScroll = Math.max(0, realTotalHeight - viewportHeight);
  const logicalScrollTop =
    useScaling && maxPhysicalScroll > 0
      ? (scrollTop / maxPhysicalScroll) * maxLogicalScroll
      : scrollTop;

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
      setBridgedLines(new Map());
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

  const topVisibleLine = Math.max(0, Math.floor(logicalScrollTop / lineHeight));
  const visibleRows = Math.max(1, Math.ceil(viewportHeight / lineHeight));

  // === 渲染窗口（固定大小）：窗口随 topVisibleLine 平移 ===
  // 缓冲取可见行与固定下限的较大者；首屏挂载时可见行为 1，固定下限避免
  // 小文件被一次全量渲染（几 KB 文件几百行会导致首屏长任务阻塞）。
  const windowBuffer = Math.max(50, visibleRows);
  const windowSize = Math.min(totalLines, visibleRows + 2 * windowBuffer);
  const maxWindowStart = Math.max(0, totalLines - windowSize);

  const desiredWindowStart = Math.max(0, Math.min(topVisibleLine - windowBuffer, maxWindowStart));

  useEffect(() => {
    setWindowStart((prev) => {
      if (
        prev > maxWindowStart ||
        topVisibleLine < prev ||
        Math.min(totalLines, topVisibleLine + visibleRows + 1) > prev + windowSize ||
        Math.abs(desiredWindowStart - prev) >= windowBuffer * 0.5
      ) {
        return desiredWindowStart;
      }
      return prev;
    });
  }, [
    desiredWindowStart,
    maxWindowStart,
    topVisibleLine,
    totalLines,
    visibleRows,
    windowBuffer,
    windowSize,
  ]);

  const windowEnd = Math.min(totalLines, windowStart + windowSize);
  // 窗口内渲染的行数
  const itemCount = windowEnd - windowStart;

  // === 尺寸监听：useLayoutEffect 同步测量确保 viewportHeight 立即可用 ===
  useLayoutEffect(() => {
    const measure = () => {
      if (containerRef.current) {
        const el = containerRef.current;
        const h = el.clientHeight;
        const w = el.clientWidth;
        if (h > 0) setViewportHeight(h);
        if (w > 0) setViewportWidth(w);
      }
    };
    measure();
    const handleResize = () => {
      measure();
    };
    window.addEventListener('resize', handleResize);
    // ResizeObserver 跟踪后续尺寸变化
    let observer: ResizeObserver | null = null;
    if (typeof ResizeObserver !== 'undefined' && containerRef.current) {
      observer = new ResizeObserver(measure);
      observer.observe(containerRef.current);
    }
    // 兜底：dockview 面板异步创建时，用 rAF+setTimeout 确保测量到
    const rafId = requestAnimationFrame(measure);
    const timerId = setTimeout(measure, 150);
    return () => {
      window.removeEventListener('resize', handleResize);
      observer?.disconnect();
      cancelAnimationFrame(rafId);
      clearTimeout(timerId);
    };
  }, []);

  // === 原生 scroll 监听：dockview 中 React onScroll 合成事件不可靠，
  // 改用原生 addEventListener 绑定容器，滚动事件经 rAF 同步到 state ===
  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    let rafId = 0;
    const onScroll = () => {
      if (rafId) return;
      rafId = requestAnimationFrame(() => {
        rafId = 0;
        const top = el.scrollTop;
        rememberScrollPosition(scrollKey, top);
        if (viewportHeightRef.current === 0) {
          const h = el.clientHeight;
          if (h > 0) setViewportHeight(h);
        }
        setScrollTop(top);
      });
    };
    el.addEventListener('scroll', onScroll, { passive: true });
    return () => {
      el.removeEventListener('scroll', onScroll);
      if (rafId) cancelAnimationFrame(rafId);
    };
  }, [scrollKey]);

  // 滚动缩放（超大文件）下滚轮按逻辑行滚动，避免物理像素被缩放比放大；横向 shift+wheel 交原生
  useEffect(() => {
    const el = containerRef.current;
    if (!el || !useScaling) return;
    const onWheel = (e: WheelEvent) => {
      if (Math.abs(e.deltaY) <= Math.abs(e.deltaX)) return;
      e.preventDefault();
      const logicalPx = wheelDeltaToLogicalPx(e.deltaY, e.deltaMode, lineHeight, viewportHeight);
      const physicalPx =
        maxLogicalScroll > 0 ? (logicalPx * maxPhysicalScroll) / maxLogicalScroll : logicalPx;
      el.scrollTop = Math.max(0, Math.min(el.scrollTop + physicalPx, maxPhysicalScroll));
    };
    el.addEventListener('wheel', onWheel, { passive: false });
    return () => el.removeEventListener('wheel', onWheel);
  }, [useScaling, maxPhysicalScroll, maxLogicalScroll, lineHeight, viewportHeight]);

  const prevFileIdRef = useRef<string | null | undefined>(undefined);

  // fileId/scrollKey 变化时重建行缓存并维持滚动位置。
  // - 首次挂载：有历史进度则恢复（跨重挂载保持位置），否则顶部。
  // - fileId 变化（同一面板，同一 uri，如工作区恢复换了 id）：保留当前滚动位置，
  //   只重建行缓存，从 store 读回并连续几帧重新断言。
  useEffect(() => {
    const isFirst = prevFileIdRef.current === undefined;
    prevFileIdRef.current = fileId;
    if (isFirst) {
      const stored = scrollKey ? LOGVIEWER_SCROLL_STORE.get(scrollKey) : undefined;
      const restoreTop = stored ? stored.scrollTop : 0;
      setBridgedLines(new Map());
      lastFetchRef.current = { start: -1, end: -1 };
      setWindowStart(0);
      setScrollTop(restoreTop);
      if (containerRef.current) containerRef.current.scrollTop = restoreTop;
    } else {
      const stored = scrollKey ? LOGVIEWER_SCROLL_STORE.get(scrollKey) : undefined;
      const keepTop = stored ? stored.scrollTop : (containerRef.current?.scrollTop ?? 0);
      setBridgedLines(new Map());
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
    requestAnimationFrame(() => {
      if (containerRef.current) {
        const h = containerRef.current.clientHeight;
        if (h > 0) setViewportHeight(h);
        const w = containerRef.current.clientWidth;
        if (w > 0) setViewportWidth(w);
      }
    });
    // fileId 变化/新文件：重新测量 viewport 由上方 rAF 兜底
  }, [fileId, scrollKey]);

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
  // 不在此清空 bridgedLines，否则切 tab（syncAll→pipelineFinished→updateTrigger）
  // 会造成占位闪烁。旧版本在途响应由 dataVersionRef 校验后丢弃。
  useEffect(() => {
    dataVersionRef.current += 1;
    lastFetchRef.current = { start: -1, end: -1 };
    pendingFetchRef.current = { start: -1, end: -1 };
    lastGapFetchRef.current = { start: -1, end: -1 };
  }, [updateTrigger, viewKey]);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  // === 按需拉取行数据（静态对称预取 + 在途不取消） ===
  const fetchStart = windowStart;
  const fetchEnd = windowEnd;

  // LOGLAYER_DEBUG 门控：关闭时零开销（O(1) 判断，不拼接字符串）
  const _isDebug = (() => {
    try {
      // eslint-disable-next-line @typescript-eslint/no-explicit-any
      return (import.meta as any).env?.VITE_DEBUG === '1';
    } catch {
      return false;
    }
  })();
  // Viewport 探针（D 视口失步）：仅 DEBUG 开启时输出，避免热路径拼接
  useEffect(() => {
    if (!_isDebug) return;
    const ratio = maxPhysicalScroll > 0 ? maxLogicalScroll / maxPhysicalScroll : 0;
    // eslint-disable-next-line no-console
    console.log(
      `[Viewport] ws=[${windowStart},${windowEnd}) desired=${desiredWindowStart} topVisible=${topVisibleLine} logical=${Math.round(logicalScrollTop)} physical=${Math.round(scrollTop)} vpH=${viewportHeight} scaling=${useScaling} ratio=${ratio.toFixed(2)} itemCount=${itemCount}`,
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
        const lines = await readProcessedLines(
          fileId,
          start,
          end - start,
          viewSession,
          viewRevision,
        );
        if (
          !mountedRef.current ||
          fetchVersion.current !== viewKey ||
          dataVersionRef.current !== requestVersion
        )
          return;
        const hasNull = lines.some((l) => l == null);
        const ok = lines.length === expected && !hasNull;
        if (ok) {
          lastFetchRef.current = { start, end };
        } else {
          // 失败/空响应/长度不足/含 null 均不标记，允许对账重试
          lastFetchRef.current = { start: -1, end: -1 };
          pendingFetchRef.current = { start: -1, end: -1 };
        }
        if (_isDebug) {
          const ms = Math.round(performance.now() - t0);
          // eslint-disable-next-line no-console
          console.log(
            `[Fetch] range=[${start},${end}) rows=${lines.length} expected=${expected} ms=${ms} fileId=${fileId} window=[${windowStart},${windowEnd}) trigger=${trigger} ok=${ok}`,
          );
        }
        setBridgedLines((prev) => {
          const next = new Map(prev);
          let added = 0;
          lines.forEach((line: unknown, idx: number) => {
            if (line == null) return;
            next.set(start + idx, line as LogLine | string);
            added++;
          });
          if (_isDebug && added !== lines.length) {
            // eslint-disable-next-line no-console
            console.log(`[Fetch] nullSkipped=${lines.length - added} range=[${start},${end})`);
          }
          if (next.size > LOG_VIEWER.MAX_CACHED_LINES) {
            const center = Math.floor((start + end) / 2);
            for (const key of next.keys()) {
              if (Math.abs(Number(key) - center) > LOG_VIEWER.CACHE_CLEAR_DISTANCE)
                next.delete(key);
            }
          }
          return next;
        });
      } catch (e) {
        if (dataVersionRef.current !== requestVersion) return;
        if (_isDebug) {
          const ms = Math.round(performance.now() - t0);
          // eslint-disable-next-line no-console
          console.log(
            `[Fetch] range=[${start},${end}) rows=0 expected=${expected} ms=${ms} fileId=${fileId} window=[${windowStart},${windowEnd}) trigger=${trigger} error=${String(e)}`,
          );
        }
        lastFetchRef.current = { start: -1, end: -1 };
        pendingFetchRef.current = { start: -1, end: -1 };
        console.error('Failed to fetch lines:', e);
      }
    })();
  }, [
    windowStart,
    windowSize,
    fileId,
    totalLines,
    updateTrigger,
    viewKey,
    viewSession,
    viewRevision,
  ]);

  // D2：渲染窗口覆盖对账——校验 [windowStart, windowEnd) 是否全部命中缓存，缺口子区间合并补拉
  useEffect(() => {
    if (!fileId || totalLines === 0) return;
    const gaps = computeMissingRanges(bridgedLines, windowStart, windowEnd);
    if (gaps.length === 0) {
      lastGapFetchRef.current = { start: -1, end: -1 };
      return;
    }
    if (_isDebug) {
      // eslint-disable-next-line no-console
      console.log(
        `[Reconcile] window=[${windowStart},${windowEnd}) gaps=${JSON.stringify(gaps)} bridgedSize=${bridgedLines.size}`,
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
        const lines = await readProcessedLines(
          fileId,
          gapStart,
          gapEnd - gapStart,
          viewSession,
          viewRevision,
        );
        if (
          !mountedRef.current ||
          fetchVersion.current !== viewKey ||
          dataVersionRef.current !== requestVersion
        )
          return;
        if (_isDebug) {
          const ms = Math.round(performance.now() - t0);
          // eslint-disable-next-line no-console
          console.log(
            `[Fetch] range=[${gapStart},${gapEnd}) rows=${lines.length} expected=${gapEnd - gapStart} ms=${ms} fileId=${fileId} window=[${windowStart},${windowEnd}) trigger=reconcile ok=${lines.length === gapEnd - gapStart && !lines.some((l) => l == null)}`,
          );
        }
        setBridgedLines((prev) => {
          const next = new Map(prev);
          lines.forEach((line: unknown, idx: number) => {
            if (line == null) return;
            next.set(gapStart + idx, line as LogLine | string);
          });
          if (next.size > LOG_VIEWER.MAX_CACHED_LINES) {
            const center = Math.floor((gapStart + gapEnd) / 2);
            for (const key of next.keys()) {
              if (Math.abs(Number(key) - center) > LOG_VIEWER.CACHE_CLEAR_DISTANCE)
                next.delete(key);
            }
          }
          return next;
        });
      } catch (e) {
        if (dataVersionRef.current !== requestVersion) return;
        // 允许下次对账重试
        lastGapFetchRef.current = { start: -1, end: -1 };
        console.error('Failed to reconcile gaps:', e);
      }
    })();
  }, [
    bridgedLines,
    windowStart,
    windowEnd,
    fileId,
    totalLines,
    viewKey,
    viewSession,
    viewRevision,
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

  // === 原生选择：向父组件报告选中文本 ===
  useEffect(() => {
    if (!onSelectedTextChange) return;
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
    };
  }, [onSelectedTextChange]);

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
      if (e.key === 'Enter' && modifier && highlightedIndex !== null) {
        e.preventDefault();
        onLineClick?.(highlightedIndex);
        return;
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [highlightedIndex, onLineClick]);

  // === context menu ===
  const handleContextMenu = (e: React.MouseEvent) => {
    e.preventDefault();
    const lineEl = (e.target as HTMLElement).closest('[data-log-index]') as HTMLElement | null;
    const index = lineEl ? Number(lineEl.dataset.logIndex) : null;
    const sel = window.getSelection();
    const selectedText = sel ? sel.toString().trim() : '';
    const line = index !== null ? bridgedLines.get(index) : undefined;
    const lineContent =
      typeof line === 'string' ? line : ((line as LogLine | undefined)?.content ?? '');
    setContextMenu({
      x: e.clientX,
      y: e.clientY,
      text: selectedText,
      lineContent,
      lineIndex: index ?? undefined,
    });
  };

  // === gutter 点击切换书签 / 内容点击选中行 ===
  const handleRowClick = (e: React.MouseEvent) => {
    const rowEl = (e.target as HTMLElement).closest('[data-log-index]') as HTMLElement | null;
    const gutterEl = (e.target as HTMLElement).closest('.log-row-gutter');
    if (!rowEl) return;
    const index = Number(rowEl.dataset.logIndex);
    const line = bridgedLines.get(index);
    const phys = line && typeof line !== 'string' ? (line as LogLine).index : index;
    if (gutterEl) {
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
    onLineClick?.(index);
  };

  // 右键菜单键盘导航：↑/↓ 循环移动焦点，Home/End 跳到首/末项
  const handleContextMenuKeyDown = (e: React.KeyboardEvent) => {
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
    if (rowEl) onLineClick?.(Number(rowEl.dataset.logIndex));
  };

  // === 渲染 ===
  const isContentReady = fileId && totalLines > 0 && viewportHeight > 0;
  const isEmptyView = !!fileId && totalLines === 0 && !isSearching;
  const showLoading = fileId && !isContentReady;

  return (
    <div className="flex-1 relative min-w-0 min-h-0">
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
          {totalLines > 0 && pendingLines > 0 && (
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
        className="h-full w-full overflow-auto relative custom-scrollbar select-text"
        style={{ backgroundColor: colors.BACKGROUND }}
        onContextMenu={handleContextMenu}
        onClick={handleRowClick}
        onDoubleClick={handleDoubleClick}
      >
        {/* 滚动 spacer：撑起滚动高度 */}
        <div style={{ height: virtualTotalHeight, width: 1, pointerEvents: 'none' }} />

        {/* 加载状态 */}
        {showLoading && (
          <div
            className="absolute top-0 left-0 flex items-center justify-center text-gray-500 text-sm"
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
              <>{isEmptyView ? '没有可见的日志行' : 'Loading lines...'}</>
            )}
          </div>
        )}

        {/* 内容视口：translateY(scrollTop) 抵消物理滚动使内容固定，窗口内行用绝对定位渲染 */}
        {isContentReady && (
          <div className="absolute top-0 left-0" style={{ height: viewportHeight, width: '100%' }}>
            <ErrorBoundary>
              {/* 滚动压缩下内容按逻辑滚动对齐（见 computeViewportTranslateY） */}
              <div
                style={{
                  transform: `translateY(${computeViewportTranslateY(windowStart, lineHeight, logicalScrollTop, scrollTop)}px)`,
                  height: itemCount * lineHeight,
                  width: '100%',
                  willChange: 'transform',
                }}
              >
                {Array.from({ length: itemCount }, (_, i) => (
                  <LogRow
                    key={windowStart + i}
                    index={windowStart + i}
                    line={bridgedLines.get(windowStart + i)}
                    layers={layers}
                    bookmarks={bookmarks}
                    colors={colors}
                    lineHeight={lineHeight}
                    gutterWidth={gutterWidth}
                    showLineNumbers={showLineNumbers}
                    showWhitespace={showWhitespace}
                    fontSize={fontSize}
                    isHighlighted={highlightedIndex === windowStart + i}
                    wordWrap={wordWrap}
                    fontFamily={fontFamily}
                    searchQuery={searchQuery}
                    searchConfig={searchConfig}
                    rawLineCount={rawCount}
                    totalLines={totalLines}
                    showVirtualLineNumbers={showVirtualLineNumbers}
                  />
                ))}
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

        {contextMenu &&
          createPortal(
            <div
              ref={contextMenuRef}
              role="menu"
              aria-label="日志行操作"
              className="context-menu-popup fixed bg-theme-surface border border-theme-default shadow-2xl rounded py-1 min-w-[160px] z-[1000] text-[12px] select-none"
              style={{
                top: contextMenuPosition?.top ?? contextMenu.y,
                left: contextMenuPosition?.left ?? contextMenu.x,
              }}
              onMouseDown={(e) => e.stopPropagation()}
              onKeyDown={handleContextMenuKeyDown}
            >
              {contextMenu.text && (
                <>
                  <button
                    role="menuitem"
                    className="w-full text-left px-3 py-1.5 hover:bg-blue-600 text-theme-primary"
                    onClick={() => {
                      void copyTextWithFeedback(contextMenu.text, '已复制选中内容');
                      setContextMenu(null);
                    }}
                  >
                    复制选中内容
                  </button>
                  <HighlightColorMenu
                    asMenuItem
                    onPick={(color) => {
                      onAddLayer?.(LayerType.HIGHLIGHT, {
                        query: contextMenu.text,
                        color,
                      });
                      setContextMenu(null);
                    }}
                  />
                  <button
                    role="menuitem"
                    className="w-full text-left px-3 py-1.5 hover:bg-blue-600 text-theme-primary"
                    onClick={() => {
                      onAddLayer?.(LayerType.FILTER, { query: contextMenu.text });
                      setContextMenu(null);
                    }}
                  >
                    以此过滤
                  </button>
                  <div role="separator" className="h-[1px] bg-theme-subtle my-1" />
                </>
              )}
              {detectJson(contextMenu.text || contextMenu.lineContent || '').valid && (
                <button
                  role="menuitem"
                  className="w-full text-left px-3 py-1.5 hover:bg-blue-600 text-theme-primary"
                  onClick={() => {
                    setExpandedJsonLine(contextMenu.lineIndex ?? null);
                    setContextMenu(null);
                  }}
                >
                  展开 JSON
                </button>
              )}
              <button
                role="menuitem"
                className="w-full text-left px-3 py-1.5 hover:bg-blue-600 text-theme-primary"
                onClick={() => {
                  const line = bridgedLines.get(contextMenu.lineIndex!);
                  const phys =
                    line && typeof line !== 'string'
                      ? (line as LogLine).index
                      : contextMenu.lineIndex!;
                  onToggleBookmark?.(phys);
                  setContextMenu(null);
                }}
              >
                切换书签
              </button>
              <button
                role="menuitem"
                className="w-full text-left px-3 py-1.5 hover:bg-blue-600 text-theme-primary"
                onClick={() => {
                  const line = bridgedLines.get(contextMenu.lineIndex!);
                  const text = typeof line === 'string' ? line : (line as LogLine)?.content || '';
                  void copyTextWithFeedback(text, '已复制整行');
                  setContextMenu(null);
                }}
              >
                复制整行
              </button>
              <button
                role="menuitem"
                className="w-full text-left px-3 py-1.5 hover:bg-blue-600 text-theme-primary"
                onClick={() => {
                  const line = bridgedLines.get(contextMenu.lineIndex!);
                  const content =
                    typeof line === 'string' ? line : (line as LogLine)?.content || '';
                  const physical =
                    line && typeof line !== 'string'
                      ? (line as LogLine).index
                      : (contextMenu.lineIndex ?? 0);
                  void copyTextWithFeedback(`${physical + 1}: ${content}`, '已复制整行（含行号）');
                  setContextMenu(null);
                }}
              >
                复制整行（含行号）
              </button>
            </div>,
            document.body,
          )}

        {commentPopover &&
          createPortal(
            <BookmarkPopover
              x={commentPopover.x}
              y={commentPopover.y}
              lineIndex={commentPopover.lineIndex}
              initialComment={commentPopover.comment}
              onSave={async (c) => {
                await onUpdateBookmarkComment?.(commentPopover.lineIndex, c);
                setCommentPopover(null);
              }}
              onRemove={() => {
                onToggleBookmark?.(commentPopover.lineIndex);
                setCommentPopover(null);
              }}
              onClose={() => setCommentPopover(null)}
            />,
            document.body,
          )}

        {expandedJsonLine !== null &&
          createPortal(
            <div className="fixed bottom-4 right-4 w-96 max-h-64 overflow-auto bg-theme-surface border border-theme-default shadow-2xl rounded z-[1000]">
              <div className="flex justify-between items-center px-3 py-2 border-b border-theme-subtle">
                <span className="text-sm font-medium text-theme-primary">
                  JSON 展开 (行 {expandedJsonLine + 1})
                </span>
                <button
                  onClick={() => setExpandedJsonLine(null)}
                  className="text-theme-muted hover:text-theme-primary"
                >
                  <svg className="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                    <path
                      strokeLinecap="round"
                      strokeLinejoin="round"
                      strokeWidth={2}
                      d="M6 18L18 6M6 6l12 12"
                    />
                  </svg>
                </button>
              </div>
              <div className="p-2">
                {(() => {
                  const line = bridgedLines.get(expandedJsonLine);
                  const content =
                    typeof line === 'string' ? line : (line as LogLine)?.content || '';
                  const { valid, data } = detectJson(content);
                  if (!valid) return <div className="text-red-400">无效的 JSON</div>;
                  return <JsonTreeView jsonString={JSON.stringify(data, null, 2)} />;
                })()}
              </div>
            </div>,
            document.body,
          )}

        <div role="status" aria-live="polite" aria-atomic="true" className="sr-only">
          {totalLines > 0 &&
            `日志视图，共 ${totalLines.toLocaleString()} 行。当前显示第 ${windowStart + 1} 到 ${windowEnd} 行`}
        </div>
      </div>

      {/* Overview Ruler（右侧分布标尺，移出滚动容器为兄弟节点，不贡献 scrollHeight） */}
      {showRuler && totalLines > 0 && (
        <div
          className="absolute right-0 top-0"
          style={{
            width: 12,
            height: viewportHeight,
            backgroundColor: colors.RULER,
            pointerEvents: 'none',
            zIndex: 5,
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
          <div
            style={{
              position: 'absolute',
              left: 0,
              top: (logicalScrollTop / Math.max(1, realTotalHeight)) * viewportHeight,
              height: Math.max(5, (viewportHeight / Math.max(1, realTotalHeight)) * viewportHeight),
              width: 12,
              border: '1px solid rgba(255,255,255,0.2)',
              boxSizing: 'border-box',
            }}
          />
        </div>
      )}
    </div>
  );
};
