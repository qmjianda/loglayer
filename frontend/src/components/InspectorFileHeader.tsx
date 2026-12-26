import React, { useEffect, useRef, useState } from 'react';
import type { FileData } from '../hooks/useFileManagement';
import { copyTextWithFeedback } from '../utils/clipboard';

interface InspectorFileHeaderProps {
  activeFile: FileData;
}

/** 检视台顶部紧凑文件栏：文件名 + 完整路径（可复制），不展示级别统计。 */
export const InspectorFileHeader: React.FC<InspectorFileHeaderProps> = ({ activeFile }) => {
  const [copied, setCopied] = useState(false);
  const copiedTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  useEffect(
    () => () => {
      if (copiedTimerRef.current !== null) clearTimeout(copiedTimerRef.current);
    },
    [],
  );

  const handleCopyPath = async () => {
    if (!activeFile.path) return;
    const ok = await copyTextWithFeedback(activeFile.path, '已复制完整路径', activeFile.path);
    if (!ok) return;
    setCopied(true);
    if (copiedTimerRef.current !== null) clearTimeout(copiedTimerRef.current);
    copiedTimerRef.current = setTimeout(() => {
      copiedTimerRef.current = null;
      setCopied(false);
    }, 1500);
  };

  return (
    <div
      data-testid="inspector-file-header"
      className="shrink-0 px-3 py-1.5 bg-theme-elevated border-b border-theme-subtle flex items-center gap-1.5 min-w-0 select-none"
    >
      <span
        className="text-[12px] font-semibold text-theme-primary truncate max-w-[45%] shrink-0"
        title={activeFile.name}
      >
        {activeFile.name}
      </span>
      {activeFile.isConverted && activeFile.convertedFrom && (
        <span
          className="shrink-0 rounded bg-theme-warning/15 px-1.5 py-0.5 text-[11px] font-medium text-theme-warning"
          title={`由转换副本打开，来源：${activeFile.convertedFrom.sourcePath}`}
        >
          已转换 · 来源{' '}
          {activeFile.convertedFrom.sourceName ||
            activeFile.convertedFrom.sourcePath.split(/[\\/]/).pop()}
        </span>
      )}
      {activeFile.path && (
        <>
          <span
            className="text-[11px] text-theme-muted font-mono truncate flex-1 min-w-0"
            title={activeFile.path}
          >
            {activeFile.path}
          </span>
          <button
            onClick={handleCopyPath}
            className={`shrink-0 p-1 rounded transition-colors cursor-pointer ${copied ? 'text-theme-success' : 'text-theme-muted hover:text-theme-primary hover:bg-theme-hover'}`}
            title={copied ? '已复制完整路径' : '复制完整路径'}
            aria-label="复制完整路径"
          >
            {copied ? (
              <svg className="w-3 h-3" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                <path
                  strokeLinecap="round"
                  strokeLinejoin="round"
                  strokeWidth="2"
                  d="M5 13l4 4L19 7"
                />
              </svg>
            ) : (
              <svg className="w-3 h-3" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                <path
                  strokeLinecap="round"
                  strokeLinejoin="round"
                  strokeWidth="2"
                  d="M8 5H6a2 2 0 00-2 2v12a2 2 0 002 2h10a2 2 0 002-2v-1M8 5a2 2 0 002 2h2a2 2 0 002-2M8 5a2 2 0 012-2h2a2 2 0 012 2m0 0h2a2 2 0 012 2v3m2 4H10m0 0l3-3m-3 3l3 3"
                />
              </svg>
            )}
          </button>
        </>
      )}
    </div>
  );
};
