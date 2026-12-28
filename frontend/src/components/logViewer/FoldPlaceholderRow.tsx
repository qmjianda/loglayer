import React, { memo } from 'react';
import { ChevronRight } from 'lucide-react';
import { LOG_VIEWER_COLORS } from '../../theme';
import {
  FOLD_COLUMN_WIDTH,
  GUTTER_PADDING,
  gutterCharWidth,
  gutterDigits,
  gutterStarSlot,
} from '../../constants';
import { foldPlaceholderLabel } from '../../utils/foldLabels';

interface FoldPlaceholderRowProps {
  /** 隐藏段起始物理行（0-based） */
  runStart: number;
  /** 隐藏段行数 */
  runLen: number;
  displayIndex: number;
  lineHeight: number;
  gutterWidth: number;
  showLineNumbers: boolean;
  showVirtualLineNumbers?: boolean;
  fontSize: number;
  fontFamily: string;
  rawLineCount: number;
  visibleLineCount: number;
  colors: typeof LOG_VIEWER_COLORS.DARK;
  onExpand: (runStart: number) => void;
}

/**
 * 前导隐藏段（含全部行被隐藏）的紧凑折叠占位行。
 *
 * - 不套用 `.log-row`，避免被计入真实日志行数量/语义；
 * - 可见内容只包含起始物理行号与 `⋯` 指示，隐藏行数/范围仅在 title/aria-label；
 * - 整行可点击并支持 Enter/Space 展开。
 */
export const FoldPlaceholderRow: React.FC<FoldPlaceholderRowProps> = memo(
  ({
    runStart,
    runLen,
    displayIndex,
    lineHeight,
    gutterWidth,
    showLineNumbers,
    showVirtualLineNumbers = true,
    fontSize,
    fontFamily,
    rawLineCount,
    visibleLineCount,
    colors,
    onExpand,
  }) => {
    const hasHidden = rawLineCount > visibleLineCount;
    const virtualVisible = showVirtualLineNumbers && hasHidden;
    const charWidth = gutterCharWidth(fontSize);
    const starSlot = gutterStarSlot(fontSize);
    const physDigits = gutterDigits(rawLineCount, 3);
    const virtDigits = gutterDigits(visibleLineCount, 2);
    const label = foldPlaceholderLabel(runStart, runLen);

    const handleExpand = (event: React.MouseEvent | React.KeyboardEvent) => {
      event.stopPropagation();
      onExpand(runStart);
    };

    const rowStyle: React.CSSProperties = {
      height: lineHeight,
      lineHeight: `${lineHeight}px`,
      backgroundColor: colors.FOLD_PLACEHOLDER_BACKGROUND,
      fontFamily,
      fontSize,
      display: 'flex',
      alignItems: 'stretch',
      whiteSpace: 'pre',
      userSelect: 'none',
    };

    const gutterStyle: React.CSSProperties = {
      position: 'sticky',
      left: 0,
      zIndex: 2,
      width: gutterWidth,
      flexShrink: 0,
      backgroundColor: colors.FOLD_PLACEHOLDER_BACKGROUND,
      color: colors.FOLD_PLACEHOLDER_TEXT,
      userSelect: 'none',
      borderRight: `1px solid ${colors.RULER}`,
    };

    return (
      <div
        className="log-fold-placeholder"
        role="button"
        tabIndex={0}
        aria-expanded="false"
        aria-label={label}
        title={label}
        data-fold-placeholder="true"
        data-run-start={runStart}
        data-display-index={displayIndex}
        style={rowStyle}
        onClick={handleExpand}
        onKeyDown={(event) => {
          if (event.key === 'Enter' || event.key === ' ') {
            event.preventDefault();
            handleExpand(event);
          }
        }}
      >
        {showLineNumbers && (
          <span className="log-fold-gutter" style={gutterStyle}>
            <span
              className="gutter-inner"
              style={{
                display: 'flex',
                height: '100%',
                alignItems: 'center',
                justifyContent: 'flex-end',
              }}
            >
              <span
                className="gutter-physical"
                style={{ display: 'flex', alignItems: 'center', flexShrink: 0 }}
              >
                <span className="gutter-star" style={{ width: starSlot, display: 'inline-block' }}>
                  {'\u00A0'}
                </span>
                <span
                  className="gutter-number"
                  style={{
                    minWidth: physDigits * charWidth,
                    textAlign: 'right',
                    flexShrink: 0,
                  }}
                >
                  {(runStart + 1).toLocaleString()}
                </span>
              </span>
              <span
                className={`gutter-virtual${virtualVisible ? '' : ' collapsed'}`}
                aria-hidden="true"
                style={{
                  width: virtualVisible ? virtDigits * charWidth + GUTTER_PADDING : 0,
                  minWidth: 0,
                  flexShrink: 0,
                  overflow: 'hidden',
                  whiteSpace: 'nowrap',
                  textAlign: 'right',
                  fontSize: '0.9em',
                  opacity: 0,
                  paddingLeft: 4,
                  borderLeft: `1px dashed ${colors.RULER}`,
                }}
              >
                {'\u00A0'}
              </span>
              <span
                className="gutter-fold"
                style={{
                  width: FOLD_COLUMN_WIDTH,
                  flexShrink: 0,
                  display: 'flex',
                  alignItems: 'center',
                  justifyContent: 'center',
                  color: colors.FOLD_CONTROL,
                }}
              >
                <ChevronRight size={14} aria-hidden="true" />
              </span>
            </span>
          </span>
        )}
        <div
          className="log-fold-placeholder-content"
          style={{
            flex: 1,
            minWidth: 0,
            display: 'flex',
            alignItems: 'center',
            padding: '0 16px 0 6px',
          }}
        >
          <span
            className="log-fold-badge"
            style={{
              backgroundColor: colors.FOLD_BADGE_BACKGROUND,
              color: colors.FOLD_BADGE_TEXT,
              borderColor: colors.RULER,
              height: Math.min(17, Math.max(12, lineHeight - 2)),
            }}
          >
            ⋯
          </span>
        </div>
      </div>
    );
  },
);

FoldPlaceholderRow.displayName = 'FoldPlaceholderRow';
