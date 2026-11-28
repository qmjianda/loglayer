import React, { useLayoutEffect, useRef, useState } from 'react';

interface BookmarkPopoverProps {
  x: number;
  y: number;
  lineIndex: number;
  initialComment: string;
  onSave: (comment: string) => void;
  onRemove: () => void;
  onClose: () => void;
}

const VIEWPORT_MARGIN = 8;

export const BookmarkPopover: React.FC<BookmarkPopoverProps> = ({
  x,
  y,
  lineIndex,
  initialComment,
  onSave,
  onRemove,
  onClose,
}) => {
  const [comment, setComment] = useState(initialComment);
  const [position, setPosition] = useState({ left: x, top: y });
  const popoverRef = useRef<HTMLDivElement>(null);

  // 避免浮层在视口右/下边缘被裁切
  useLayoutEffect(() => {
    const rect = popoverRef.current?.getBoundingClientRect();
    if (!rect) return;
    const maxLeft = Math.max(VIEWPORT_MARGIN, window.innerWidth - rect.width - VIEWPORT_MARGIN);
    const maxTop = Math.max(VIEWPORT_MARGIN, window.innerHeight - rect.height - VIEWPORT_MARGIN);
    setPosition({
      left: Math.min(Math.max(VIEWPORT_MARGIN, x), maxLeft),
      top: Math.min(Math.max(VIEWPORT_MARGIN, y), maxTop),
    });
  }, [x, y]);

  useLayoutEffect(() => {
    const handleClickOutside = (e: MouseEvent) => {
      if (popoverRef.current && !popoverRef.current.contains(e.target as Node)) {
        onClose();
      }
    };
    document.addEventListener('mousedown', handleClickOutside);
    return () => document.removeEventListener('mousedown', handleClickOutside);
  }, [onClose]);

  return (
    <div
      ref={popoverRef}
      style={{
        position: 'fixed',
        top: position.top,
        left: position.left,
        zIndex: 1001,
      }}
      role="dialog"
      aria-label="书签注释"
      data-testid="bookmark-popover"
      className="bookmark-popover bg-theme-surface border border-theme-default shadow-2xl rounded-lg p-3 min-w-[280px] flex flex-col text-theme-primary"
      onMouseDown={(e) => e.stopPropagation()}
    >
      <div className="flex items-center justify-between mb-3">
        <div className="flex items-center gap-2">
          <div className="w-2 h-2 rounded-full bg-amber-500 animate-pulse" aria-hidden="true" />
          <span className="text-[10px] text-theme-muted uppercase font-bold tracking-wider">
            书签注释 #{(lineIndex + 1).toLocaleString()}
          </span>
        </div>
        <button
          type="button"
          onClick={onClose}
          className="p-0.5 rounded text-theme-muted hover:text-theme-primary hover:bg-theme-hover transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-amber-500"
          aria-label="关闭书签注释"
        >
          <svg className="w-3 h-3" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path
              strokeLinecap="round"
              strokeLinejoin="round"
              strokeWidth={2}
              d="M6 18L18 6M6 6l12 12"
            />
          </svg>
        </button>
      </div>

      <textarea
        autoFocus
        aria-label="书签注释内容"
        className="bg-theme-base border border-theme-default text-theme-primary p-2.5 text-xs rounded-md outline-none focus:border-amber-500/50 focus:ring-1 focus:ring-amber-500/20 transition-all resize-none h-28 mb-3 placeholder:text-theme-muted"
        placeholder="在此输入您的书签说明（Markdown 支持）..."
        value={comment}
        onChange={(e) => setComment(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) {
            e.preventDefault();
            onSave(comment);
          }
          if (e.key === 'Escape') {
            e.preventDefault();
            onClose();
          }
        }}
      />

      <div className="flex justify-between items-center gap-3">
        <button
          type="button"
          onClick={onRemove}
          className="flex items-center gap-1.5 px-2 py-1.5 text-[10px] text-red-500 hover:text-red-400 hover:bg-red-500/10 rounded transition-all group focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-red-500"
        >
          <svg
            className="w-3 h-3 opacity-70 group-hover:opacity-100"
            fill="none"
            stroke="currentColor"
            viewBox="0 0 24 24"
            aria-hidden="true"
          >
            <path
              strokeLinecap="round"
              strokeLinejoin="round"
              strokeWidth={2}
              d="M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v6m4-6v6m1-10V4a1 1 0 00-1-1h-4a1 1 0 00-1 1v3M4 7h16"
            />
          </svg>
          移除书签
        </button>

        <div className="flex items-center gap-1">
          <button
            type="button"
            onClick={onClose}
            className="px-3 py-1.5 text-[11px] text-theme-secondary hover:text-theme-primary transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-amber-500 rounded"
          >
            取消
          </button>
          <button
            type="button"
            onClick={() => onSave(comment)}
            className="px-4 py-1.5 bg-amber-600 hover:bg-amber-500 text-white rounded text-[11px] font-medium transition-all shadow-lg shadow-amber-900/20 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-amber-400"
          >
            保存修改
          </button>
        </div>
      </div>
      <div className="mt-2.5 pt-2 border-t border-theme-subtle flex justify-end">
        <span className="text-[9px] text-theme-muted">Ctrl + Enter 快速保存</span>
      </div>
    </div>
  );
};
