import React, { memo, useMemo } from 'react';
import { ChevronDown, ChevronRight } from 'lucide-react';
import { LogLine, SearchConfig } from '../../types';
import { LOG_VIEWER_COLORS } from '../../theme';
import { renderLayers, renderWithIsolation } from '../../rendering/registry';
import { mapEngineSegments, parseRowBackgroundToken } from '../../rendering/styleToken';
import { EMPTY_LAYER_PLAN, LayerPlan } from '../../rendering/layerPlan';
import type { RenderResult } from '../../rendering/types';
import {
  FOLD_COLUMN_WIDTH,
  gutterDigits,
  gutterCharWidth,
  gutterStarSlot,
  GUTTER_PADDING,
} from '../../constants';
import { foldToggleAriaLabel, foldToggleTitle } from '../../utils/foldLabels';

export interface LogRowFoldControl {
  runStart: number;
  runLen: number;
  expanded: boolean;
}

interface HighlightSegment {
  start: number;
  end: number;
  color: string;
  opacity: number;
  isSearch: boolean;
}

const EMPTY_LAYER_RESULT: RenderResult = { segments: [], rowStyle: undefined };

interface LogRowProps {
  index: number;
  line: LogLine | string | undefined;
  /** 当前文件的图层计划（由 LogViewer 按 layers 构建一次，所有行共享） */
  layerPlan?: LayerPlan;
  /** 书签数据（物理行号 → 注释），isMarked 判定与书签样式数据源（fix-bookmark-filter-index：锚定物理行号） */
  bookmarks?: Record<number, string>;
  colors: typeof LOG_VIEWER_COLORS.DARK;
  lineHeight: number;
  gutterWidth: number;
  showLineNumbers: boolean;
  showWhitespace: boolean;
  fontSize: number;
  isHighlighted: boolean;
  wordWrap: boolean;
  fontFamily: string;
  searchQuery?: string;
  searchConfig?: SearchConfig;
  /** 原始文件行数（物理行号位数与虚拟列折叠判定依据） */
  rawLineCount: number;
  /** 当前可见行数（过滤后） */
  totalLines: number;
  /** 设置项：显示虚拟行号（默认 true） */
  showVirtualLineNumbers?: boolean;
  /** 可见结果中的稳定虚拟序号；显式 null 表示上下文/占位行（虚拟列留空） */
  visualIndex?: number | null;
  /** 是否为被过滤隐藏、当前临时展开的上下文行 */
  hiddenContext?: boolean;
  /** 相邻隐藏段折叠控制（折叠/展开锚点或前导展开段首行） */
  foldControl?: LogRowFoldControl | null;
  /** 点击折叠/展开控制回调 */
  onToggleFold?: (runStart: number, expanded: boolean) => void;
}

interface ActiveHighlight {
  order: number;
  end: number;
  color: string;
  opacity: number;
  isSearch: boolean;
}

/**
 * Merge potentially overlapping highlights into non-overlapping segments covering `[0, contentLength)`.
 *
 * 重叠时输入顺序靠后的高亮优先（图层段在前、搜索段在后，因此搜索高亮可见；
 * 多个图层段时后段覆盖前段）。使用按优先级的大顶堆扫描所有端点，复杂度 O(k log k)，
 * 输出段严格连续且不重复、不遗漏字符。
 */
function mergeHighlights(
  highlights: Array<{
    start: number;
    end: number;
    color: string;
    opacity: number;
    isSearch?: boolean;
  }>,
  contentLength: number,
): HighlightSegment[] {
  if (contentLength <= 0) return [];

  const normalized: Array<{
    order: number;
    start: number;
    end: number;
    color: string;
    opacity: number;
    isSearch: boolean;
  }> = [];
  highlights.forEach((highlight, index) => {
    const start = Math.max(0, Math.min(contentLength, highlight.start));
    const end = Math.max(0, Math.min(contentLength, highlight.end));
    if (end <= start) return;
    normalized.push({
      order: index,
      start,
      end,
      color: highlight.color,
      opacity: highlight.opacity,
      isSearch: !!highlight.isSearch,
    });
  });

  if (normalized.length === 0) {
    return [{ start: 0, end: contentLength, color: '', opacity: 100, isSearch: false }];
  }

  const byStart = [...normalized].sort((a, b) => a.start - b.start);
  const boundaries: number[] = [0, contentLength];
  for (const item of normalized) {
    boundaries.push(item.start, item.end);
  }
  boundaries.sort((a, b) => a - b);

  const heap: ActiveHighlight[] = [];
  const pushActive = (item: ActiveHighlight) => {
    heap.push(item);
    let child = heap.length - 1;
    while (child > 0) {
      const parent = (child - 1) >> 1;
      if (heap[parent].order >= heap[child].order) break;
      [heap[parent], heap[child]] = [heap[child], heap[parent]];
      child = parent;
    }
  };
  const popActive = () => {
    const top = heap[0];
    const tail = heap.pop();
    if (heap.length > 0 && tail) {
      heap[0] = tail;
      let parent = 0;
      for (;;) {
        const left = parent * 2 + 1;
        const right = left + 1;
        let largest = parent;
        if (left < heap.length && heap[left].order > heap[largest].order) largest = left;
        if (right < heap.length && heap[right].order > heap[largest].order) largest = right;
        if (largest === parent) break;
        [heap[parent], heap[largest]] = [heap[largest], heap[parent]];
        parent = largest;
      }
    }
    return top;
  };

  const uniqueBoundaries: number[] = [];
  for (const value of boundaries) {
    if (uniqueBoundaries.length === 0 || uniqueBoundaries[uniqueBoundaries.length - 1] !== value) {
      uniqueBoundaries.push(value);
    }
  }

  const segments: HighlightSegment[] = [];
  let nextHighlight = 0;
  for (let i = 0; i + 1 < uniqueBoundaries.length; i += 1) {
    const x = uniqueBoundaries[i];
    const nextX = uniqueBoundaries[i + 1];
    while (nextHighlight < byStart.length && byStart[nextHighlight].start <= x) {
      const item = byStart[nextHighlight];
      pushActive({
        order: item.order,
        end: item.end,
        color: item.color,
        opacity: item.opacity,
        isSearch: item.isSearch,
      });
      nextHighlight += 1;
    }
    while (heap.length > 0 && heap[0].end <= x) {
      popActive();
    }
    const active = heap[0];
    const color = active ? active.color : '';
    const opacity = active ? active.opacity : 100;
    const isSearch = active ? active.isSearch : false;
    const previous = segments[segments.length - 1];
    if (
      previous &&
      previous.end === x &&
      previous.color === color &&
      previous.opacity === opacity &&
      previous.isSearch === isSearch
    ) {
      previous.end = nextX;
    } else {
      segments.push({ start: x, end: nextX, color, opacity, isSearch });
    }
  }
  return segments;
}

/** 计算原始文本区间在 showWhitespace 展开后的显示长度（tab 展开为两个 UTF-16 单元，其余 1:1）。 */
function expandedLength(content: string, start: number, end: number): number {
  let length = 0;
  for (let i = start; i < end && i < content.length; i += 1) {
    length += content.charCodeAt(i) === 9 ? 2 : 1;
  }
  return length;
}

/** 将原始内容坐标的高亮段映射到空白展开后的显示坐标，避免 tab 之后的段错位。 */
function mapSegmentsToDisplay(content: string, segments: HighlightSegment[]): HighlightSegment[] {
  if (segments.length === 0 || !content.includes('\t')) return segments;
  const mapped: HighlightSegment[] = [];
  let rawCursor = 0;
  let displayCursor = 0;
  for (const segment of segments) {
    if (segment.start > rawCursor) {
      displayCursor += expandedLength(content, rawCursor, segment.start);
      rawCursor = segment.start;
    }
    const start = displayCursor;
    displayCursor += expandedLength(content, segment.start, segment.end);
    rawCursor = Math.max(rawCursor, segment.end);
    mapped.push({ ...segment, start, end: displayCursor });
  }
  return mapped;
}

/**
 * LogRow - 单个日志行的 DOM 渲染组件。
 *
 * 由 LogViewer 固定渲染窗口按需挂载可见行。
 * - 原生 DOM 文本：浏览器处理选择/复制/中文/字体
 * - 高亮（搜索/图层）经 CSS 实现，与文字精确对齐
 * - 行号 gutter 为 sticky 列，水平滚动时固定
 */
export const LogRow: React.FC<LogRowProps> = memo(
  ({
    index,
    line,
    colors,
    lineHeight,
    gutterWidth,
    showLineNumbers,
    showWhitespace,
    fontSize,
    isHighlighted,
    wordWrap,
    fontFamily,
    layerPlan = EMPTY_LAYER_PLAN,
    bookmarks = {},
    searchQuery = '',
    searchConfig,
    rawLineCount,
    totalLines,
    showVirtualLineNumbers = true,
    visualIndex,
    hiddenContext = false,
    foldControl = null,
    onToggleFold,
  }) => {
    const logLine = line && typeof line !== 'string' ? (line as LogLine) : null;
    const content = typeof line === 'string' ? line : logLine?.content || '';
    // 物理行号（0-based）：对象形态取 line.index；纯字符串形态退化用视觉索引兜底（D5）
    const physIndex = logLine?.index ?? index;
    const isMarked = bookmarks[physIndex] !== undefined;
    const isLoaded = line !== undefined;
    const hasHidden = rawLineCount > totalLines;
    // 虚拟列仅在有过滤且设置开启时展开
    const virtualVisible = showVirtualLineNumbers && hasHidden;
    // 折叠列在存在隐藏行时预留；未隐藏时保持既有布局
    const showFoldColumn = hasHidden;
    const virtualNumber = visualIndex === undefined ? index : visualIndex;
    // 字符宽/星标槽按实际字号计算（等宽字体 ch≈0.6em），字号变化时随重渲染自动跟随
    const charWidth = gutterCharWidth(fontSize);
    const starSlot = gutterStarSlot(fontSize);
    const physDigits = gutterDigits(rawLineCount, 3);
    const virtDigits = gutterDigits(totalLines, 2);

    const displayContent = useMemo(() => {
      if (!showWhitespace) return content;
      return content.replace(/ /g, '\u00B7').replace(/\t/g, '\u2192 ');
    }, [content, showWhitespace]);

    // 前端按 per-tab 词/配置即时计算搜索高亮（memoize by content+query）
    const searchSegments = useMemo(() => {
      if (!searchQuery) return [];
      const result = renderWithIsolation('HIGHLIGHT', content, {
        query: searchQuery,
        regex: searchConfig?.regex ?? false,
        caseSensitive: searchConfig?.caseSensitive ?? false,
        wholeWord: searchConfig?.wholeWord ?? false,
        color: isHighlighted ? colors.CURRENT_LINE : colors.SEARCH_HIGHLIGHT,
        opacity: 100,
        isSearch: true,
      });
      return result.segments;
    }, [content, searchQuery, searchConfig, isHighlighted, colors]);

    const engineSegments = logLine?.segments;
    const engineRowStyle = logLine?.rowStyle;

    // 优先使用引擎渲染段（style_token 仅映射主题 CSS）；旧数据/测试无 segments 时回退本地渲染。
    const layerResult = useMemo(() => {
      if (engineSegments !== undefined) {
        const background = parseRowBackgroundToken(engineRowStyle?.backgroundToken);
        return {
          segments: mapEngineSegments(content, engineSegments),
          rowStyle: background ? { backgroundColor: background } : undefined,
        };
      }
      if (layerPlan.types.length === 0) return EMPTY_LAYER_RESULT;
      return renderLayers(layerPlan.types, content, layerPlan.configs, layerPlan.signature);
    }, [layerPlan, content, engineSegments, engineRowStyle?.backgroundToken]);

    const rawSegments = useMemo(() => {
      const layerHighlights = (layerResult.segments || []).filter((h) => !h.isSearch);
      // 高亮段始终基于原始内容坐标；空白展开只影响最终显示坐标（见下方映射）。
      return mergeHighlights([...layerHighlights, ...searchSegments], content.length);
    }, [layerResult.segments, searchSegments, content.length]);

    const segments = useMemo(
      () => (showWhitespace ? mapSegmentsToDisplay(content, rawSegments) : rawSegments),
      [content, rawSegments, showWhitespace],
    );

    const rowBackground = isHighlighted
      ? colors.HIGHLIGHT_LINE
      : hiddenContext
        ? colors.FOLD_CONTEXT_BACKGROUND
        : layerResult.rowStyle?.backgroundColor ||
          (isMarked ? colors.BOOKMARK_BACKGROUND : 'transparent');

    const textColor =
      hiddenContext && !isHighlighted
        ? colors.FOLD_CONTEXT_TEXT
        : layerResult.rowStyle?.color || colors.TEXT;

    const rowStyleCSS: React.CSSProperties = {
      height: lineHeight,
      lineHeight: `${lineHeight}px`,
      backgroundColor: rowBackground,
      fontFamily,
      fontSize,
      display: 'flex',
      alignItems: 'stretch',
      whiteSpace: wordWrap ? 'pre-wrap' : 'pre',
      wordBreak: wordWrap ? 'break-all' : undefined,
    };

    const gutterBackground = isHighlighted
      ? colors.HIGHLIGHT_LINE
      : hiddenContext
        ? colors.FOLD_CONTEXT_BACKGROUND
        : colors.GUTTER;

    const gutterStyle: React.CSSProperties = {
      position: 'sticky',
      left: 0,
      zIndex: 2,
      width: gutterWidth,
      flexShrink: 0,
      backgroundColor: gutterBackground,
      color: isHighlighted
        ? colors.CURRENT_LINE
        : hiddenContext
          ? colors.FOLD_CONTEXT_TEXT
          : colors.GUTTER_TEXT,
      cursor: 'pointer',
      userSelect: 'none',
      borderRight: `1px solid ${colors.RULER}`,
    };

    const foldAriaLabel = foldControl
      ? foldToggleAriaLabel(foldControl.runStart, foldControl.runLen, foldControl.expanded)
      : undefined;
    const foldTitle = foldControl
      ? foldToggleTitle(foldControl.runStart, foldControl.runLen, foldControl.expanded)
      : undefined;

    return (
      <div
        className={`log-row${hiddenContext ? ' log-row-context' : ''}`}
        data-log-index={index}
        data-physical-index={logLine ? physIndex : undefined}
        data-log-context={hiddenContext ? 'true' : undefined}
        data-highlighted={isHighlighted ? 'true' : undefined}
        style={rowStyleCSS}
      >
        {showLineNumbers && (
          <span className="log-row-gutter" style={gutterStyle}>
            <span
              className="gutter-inner"
              style={{
                display: 'flex',
                height: '100%',
                alignItems: 'center',
                justifyContent: 'flex-end',
              }}
            >
              {/* 物理列（主）：星标槽 + 物理行号，数字右对齐且不被星标覆盖 */}
              <span className="gutter-physical" style={{ flexShrink: 0 }}>
                <span
                  className="gutter-star"
                  style={{
                    width: starSlot,
                    display: 'inline-block',
                    textAlign: 'center',
                    flexShrink: 0,
                    color: colors.BOOKMARK_INDICATOR,
                    fontWeight: 700,
                  }}
                >
                  {isMarked ? (bookmarks[physIndex] ? '★' : '●') : '\u00A0'}
                </span>
                <span
                  className="gutter-number"
                  style={{
                    minWidth: physDigits * charWidth,
                    textAlign: 'right',
                    flexShrink: 0,
                    overflow: 'hidden',
                  }}
                >
                  {(physIndex + 1).toLocaleString()}
                </span>
              </span>
              {/* 虚拟列（辅）：过滤序号，无过滤时折叠为 0 宽（150ms 过渡） */}
              <span
                className={`gutter-virtual${virtualVisible ? '' : ' collapsed'}`}
                aria-hidden={virtualVisible ? undefined : 'true'}
                style={{
                  width: virtualVisible ? virtDigits * charWidth + GUTTER_PADDING : 0,
                  minWidth: 0,
                  flexShrink: 0,
                  overflow: 'hidden',
                  whiteSpace: 'nowrap',
                  textAlign: 'right',
                  fontSize: '0.9em',
                  opacity: virtualVisible ? 1 : 0,
                  paddingLeft: 4,
                  borderLeft: `1px dashed ${isHighlighted ? colors.CURRENT_LINE : colors.RULER}`,
                  transition: 'width 150ms ease, opacity 150ms ease',
                }}
              >
                {virtualNumber != null ? (virtualNumber + 1).toLocaleString() : ''}
              </span>
              {showFoldColumn && (
                <span
                  className="gutter-fold"
                  style={{
                    width: FOLD_COLUMN_WIDTH,
                    flexShrink: 0,
                    display: 'flex',
                    alignItems: 'center',
                    justifyContent: 'center',
                  }}
                >
                  {foldControl && (
                    <button
                      type="button"
                      className="log-fold-button"
                      data-fold-action={foldControl.expanded ? 'collapse' : 'expand'}
                      data-run-start={foldControl.runStart}
                      aria-expanded={foldControl.expanded}
                      aria-label={foldAriaLabel}
                      title={foldTitle}
                      style={{
                        color: colors.FOLD_CONTROL,
                        height: Math.min(20, lineHeight),
                      }}
                      onClick={(event) => {
                        event.stopPropagation();
                        onToggleFold?.(foldControl.runStart, !foldControl.expanded);
                      }}
                    >
                      {foldControl.expanded ? (
                        <ChevronDown size={14} aria-hidden="true" />
                      ) : (
                        <ChevronRight size={14} aria-hidden="true" />
                      )}
                    </button>
                  )}
                </span>
              )}
            </span>
          </span>
        )}
        {isLoaded ? (
          <span className="log-row-content" style={{ flex: 1, minWidth: 0, color: textColor }}>
            {segments.map((seg, i) => {
              const text = displayContent.substring(seg.start, seg.end);
              if (seg.isSearch) {
                return (
                  <mark key={i} style={{ backgroundColor: seg.color, color: '#000' }}>
                    {text}
                  </mark>
                );
              }
              if (seg.color) {
                const alphaHex = Math.max(
                  0,
                  Math.min(255, Math.floor(((seg.opacity ?? 100) / 100) * 255)),
                )
                  .toString(16)
                  .padStart(2, '0');
                return (
                  <span
                    key={i}
                    style={{
                      color: seg.color.startsWith('#') ? `${seg.color}${alphaHex}` : seg.color,
                    }}
                  >
                    {text}
                  </span>
                );
              }
              return <span key={i}>{text}</span>;
            })}
          </span>
        ) : (
          // 骨架占位：数据未加载时显示行号 + 灰色骨架条，滚动期间位置/行号即时可见
          <span
            className="log-row-content log-row-skeleton"
            style={{ flex: 1, minWidth: 0 }}
            aria-busy="true"
          >
            <span
              style={{
                display: 'inline-block',
                width: Math.min(60 + (index % 40) * 3, 80) + '%',
                height: Math.max(10, lineHeight - 8),
                marginTop: Math.max(2, (lineHeight - 12) / 2),
                backgroundColor: colors.GUTTER_TEXT,
                opacity: 0.35,
                borderRadius: 2,
              }}
            />
          </span>
        )}
        {isLoaded && foldControl && !foldControl.expanded && (
          <button
            type="button"
            className="log-fold-badge"
            data-fold-action="expand"
            data-run-start={foldControl.runStart}
            aria-label={foldAriaLabel}
            title={foldTitle}
            style={{
              backgroundColor: colors.FOLD_BADGE_BACKGROUND,
              color: colors.FOLD_BADGE_TEXT,
              borderColor: colors.RULER,
              marginRight: 8,
              alignSelf: 'center',
              height: Math.min(17, Math.max(12, lineHeight - 2)),
            }}
            onClick={(event) => {
              event.stopPropagation();
              onToggleFold?.(foldControl.runStart, true);
            }}
          >
            ⋯
          </button>
        )}
      </div>
    );
  },
);

LogRow.displayName = 'LogRow';
