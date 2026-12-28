import React from 'react';
import { handleActivationKey } from '../utils/keyboard';

interface InspectorBookmarksProps {
  bookmarks: Record<number, string>;
  previews: Record<number, string>;
  /** 内容锚点无法重定位（源内容被替换/移动）的书签行：展示悬空提示但保留原记录 */
  danglingBookmarks?: Record<number, boolean>;
  onToggleBookmark: (lineIndex: number) => void;
  onClearBookmarks: () => void;
  onJumpToBookmark: (idx: number) => void;
}

export const InspectorBookmarks: React.FC<InspectorBookmarksProps> = ({
  bookmarks,
  previews,
  danglingBookmarks = {},
  onToggleBookmark,
  onClearBookmarks,
  onJumpToBookmark,
}) => {
  return (
    <div className="flex flex-col">
      {Object.keys(bookmarks).length === 0 ? (
        <div className="px-3 py-4 text-center">
          <p className="text-[11px] text-theme-muted italic">暂无书签。点击行号区域可添加。</p>
        </div>
      ) : (
        Object.entries(bookmarks)
          .sort(([a], [b]) => Number(a) - Number(b))
          .map(([lineIdx, comment]) => {
            const idx = Number(lineIdx);
            const preview = previews[idx];
            return (
              <div
                key={idx}
                role="button"
                tabIndex={0}
                className="group flex flex-col px-3 py-1.5 hover:bg-theme-hover cursor-pointer border-l-2 border-transparent hover:border-theme-warning transition-all"
                onClick={(e) => {
                  e.stopPropagation();
                  onJumpToBookmark(idx);
                }}
                onKeyDown={(e) => handleActivationKey(e, () => onJumpToBookmark(idx))}
              >
                <div className="flex items-center justify-between mb-0.5">
                  <div className="flex items-center gap-2">
                    <span className="text-theme-warning text-[11px] font-mono">
                      #{(idx + 1).toLocaleString()}
                    </span>
                    {danglingBookmarks[idx] && (
                      <span
                        title="原内容已变化，锚点悬空"
                        className="text-[11px] px-1 py-0.5 rounded bg-theme-danger/15 text-theme-danger border border-theme-danger/30"
                      >
                        悬空
                      </span>
                    )}
                    {comment && (
                      <span className="text-[11px] text-theme-primary truncate max-w-[140px] font-medium">
                        {comment}
                      </span>
                    )}
                  </div>
                  <button
                    type="button"
                    aria-label="删除书签"
                    onClick={(e) => {
                      e.stopPropagation();
                      onToggleBookmark(idx);
                    }}
                    className="opacity-0 group-hover:opacity-100 focus-visible:opacity-100 text-theme-muted hover:text-theme-danger transition-all p-1"
                    title="删除书签"
                  >
                    <svg
                      className="w-3 h-3"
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
                  </button>
                </div>
                {preview ? (
                  <div className="text-[11px] text-theme-muted font-mono truncate bg-theme-elevated rounded px-1.5 py-0.5 border border-theme-subtle italic">
                    {preview}
                  </div>
                ) : (
                  <div className="text-[11px] text-theme-muted italic">正在加载预览...</div>
                )}
              </div>
            );
          })
      )}
    </div>
  );
};
