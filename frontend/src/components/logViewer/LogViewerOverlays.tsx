import React from 'react';
import { createPortal } from 'react-dom';
import { BookmarkPopover } from '../BookmarkPopover';
import { JsonTreeView } from '../JsonTreeView';
import { HighlightColorMenu } from './HighlightColorMenu';
import { detectJson } from '../../utils/jsonTree';
import { copyTextWithFeedback } from '../../utils/clipboard';
import { useFocusReturn } from '../../hooks/useFocusReturn';
import { syncRovingTabIndex } from '../../utils/keyboard';
import { LayerType } from '../../types';
import type { DisplayRow } from '../../generated/rpc';

export interface ContextMenuState {
  x: number;
  y: number;
  text: string;
  lineContent?: string;
  lineIndex?: number;
}

export interface CommentPopoverState {
  x: number;
  y: number;
  lineIndex: number;
  comment: string;
}

interface LogViewerOverlaysProps {
  contextMenu: ContextMenuState | null;
  contextMenuPosition: { left: number; top: number } | null;
  contextMenuRef: React.RefObject<HTMLDivElement | null>;
  fallbackFocusRef?: React.RefObject<HTMLDivElement | null>;
  onContextMenuKeyDown: (e: React.KeyboardEvent) => void;
  onCloseContextMenu: () => void;
  onExpandJson: (lineIndex: number | null) => void;
  onAddLayer?: (type: LayerType, config?: any) => void;
  onToggleBookmark?: (lineIndex: number) => void;
  onUpdateBookmarkComment?: (lineIndex: number, comment: string) => void | Promise<void>;
  displayRows: Map<number, DisplayRow>;
  commentPopover: CommentPopoverState | null;
  onCloseComment: () => void;
  expandedJsonLine: number | null;
  onCloseJson: () => void;
}

interface ContextMenuPopupProps {
  contextMenu: ContextMenuState;
  contextLine: { index: number; content: string } | null;
  contextMenuPosition: { left: number; top: number } | null;
  contextMenuRef: React.RefObject<HTMLDivElement | null>;
  fallbackFocusRef?: React.RefObject<HTMLDivElement | null>;
  onContextMenuKeyDown: (e: React.KeyboardEvent) => void;
  onCloseContextMenu: () => void;
  onExpandJson: (lineIndex: number | null) => void;
  onAddLayer?: (type: LayerType, config?: any) => void;
  onToggleBookmark?: (lineIndex: number) => void;
}

/** 仅在右键菜单打开时挂载：挂载时捕获触发焦点，关闭卸载时归还。 */
const ContextMenuPopup: React.FC<ContextMenuPopupProps> = ({
  contextMenu,
  contextLine,
  contextMenuPosition,
  contextMenuRef,
  fallbackFocusRef,
  onContextMenuKeyDown,
  onCloseContextMenu,
  onExpandJson,
  onAddLayer,
  onToggleBookmark,
}) => {
  useFocusReturn(contextMenuRef, fallbackFocusRef?.current ?? null);
  return createPortal(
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
      onKeyDown={onContextMenuKeyDown}
      onFocus={(e) => syncRovingTabIndex(contextMenuRef.current, e.target as Element)}
    >
      {contextMenu.text && (
        <>
          <button
            role="menuitem"
            className="w-full text-left px-3 py-1.5 hover:bg-theme-accent-strong hover:text-white text-theme-primary"
            onClick={() => {
              void copyTextWithFeedback(contextMenu.text, '已复制选中内容');
              onCloseContextMenu();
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
              onCloseContextMenu();
            }}
          />
          <button
            role="menuitem"
            className="w-full text-left px-3 py-1.5 hover:bg-theme-accent-strong hover:text-white text-theme-primary"
            onClick={() => {
              onAddLayer?.(LayerType.FILTER, { query: contextMenu.text });
              onCloseContextMenu();
            }}
          >
            以此过滤
          </button>
        </>
      )}
      {contextMenu.text && contextLine && (
        <div role="separator" className="h-[1px] bg-theme-subtle my-1" />
      )}
      {contextLine && detectJson(contextLine.content).valid && (
        <button
          role="menuitem"
          className="w-full text-left px-3 py-1.5 hover:bg-theme-accent-strong hover:text-white text-theme-primary"
          onClick={() => {
            onExpandJson(contextMenu.lineIndex ?? null);
            onCloseContextMenu();
          }}
        >
          展开 JSON
        </button>
      )}
      {contextLine && (
        <>
          <button
            role="menuitem"
            className="w-full text-left px-3 py-1.5 hover:bg-theme-accent-strong hover:text-white text-theme-primary"
            onClick={() => {
              onToggleBookmark?.(contextLine.index);
              onCloseContextMenu();
            }}
          >
            切换书签
          </button>
          <button
            role="menuitem"
            className="w-full text-left px-3 py-1.5 hover:bg-theme-accent-strong hover:text-white text-theme-primary"
            onClick={() => {
              void copyTextWithFeedback(contextLine.content, '已复制整行');
              onCloseContextMenu();
            }}
          >
            复制整行
          </button>
          <button
            role="menuitem"
            className="w-full text-left px-3 py-1.5 hover:bg-theme-accent-strong hover:text-white text-theme-primary"
            onClick={() => {
              void copyTextWithFeedback(
                `${contextLine.index + 1}: ${contextLine.content}`,
                '已复制整行（含行号）',
              );
              onCloseContextMenu();
            }}
          >
            复制整行（含行号）
          </button>
        </>
      )}
    </div>,
    document.body,
  );
};

/** LogViewer 的三个 portal 浮层：右键菜单、书签注释、JSON 展开。 */
export const LogViewerOverlays: React.FC<LogViewerOverlaysProps> = ({
  contextMenu,
  contextMenuPosition,
  contextMenuRef,
  fallbackFocusRef,
  onContextMenuKeyDown,
  onCloseContextMenu,
  onExpandJson,
  onAddLayer,
  onToggleBookmark,
  onUpdateBookmarkComment,
  displayRows,
  commentPopover,
  onCloseComment,
  expandedJsonLine,
  onCloseJson,
}) => {
  const lineAt = (index: number | undefined): { index: number; content: string } | null => {
    if (index === undefined) return null;
    const row = displayRows.get(index);
    if (!row || row.kind !== 'line') return null;
    return { index: row.index, content: row.content };
  };
  const contextLine = contextMenu ? lineAt(contextMenu.lineIndex) : null;
  return (
    <>
      {contextMenu && (
        <ContextMenuPopup
          contextMenu={contextMenu}
          contextLine={contextLine}
          contextMenuPosition={contextMenuPosition}
          contextMenuRef={contextMenuRef}
          fallbackFocusRef={fallbackFocusRef}
          onContextMenuKeyDown={onContextMenuKeyDown}
          onCloseContextMenu={onCloseContextMenu}
          onExpandJson={onExpandJson}
          onAddLayer={onAddLayer}
          onToggleBookmark={onToggleBookmark}
        />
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
              onCloseComment();
            }}
            onRemove={() => {
              onToggleBookmark?.(commentPopover.lineIndex);
              onCloseComment();
            }}
            onClose={onCloseComment}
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
                aria-label="关闭 JSON 展开"
                onClick={onCloseJson}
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
                const content = lineAt(expandedJsonLine)?.content ?? '';
                const { valid, data } = detectJson(content);
                if (!valid) return <div className="text-theme-danger">无效的 JSON</div>;
                return <JsonTreeView jsonString={JSON.stringify(data, null, 2)} />;
              })()}
            </div>
          </div>,
          document.body,
        )}
    </>
  );
};
