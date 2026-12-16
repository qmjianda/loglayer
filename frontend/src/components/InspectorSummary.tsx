import React, { useState } from 'react';
import { FileData } from '../hooks/useFileManagement';
import { LogLevelStats } from '../types';
import { copyTextWithFeedback } from '../utils/clipboard';

interface InspectorSummaryProps {
  activeFile: FileData;
  logLevelStats: LogLevelStats;
  loading?: boolean;
  activeLevels?: string[];
  onToggleLevel?: (level: string) => void;
}

const LEVELS: { key: keyof LogLevelStats; label: string; color: string }[] = [
  { key: 'FATAL', label: 'FATAL', color: 'bg-theme-danger-strong' },
  { key: 'ERROR', label: 'ERROR', color: 'bg-theme-error' },
  { key: 'WARN', label: 'WARN', color: 'bg-theme-warning' },
  { key: 'INFO', label: 'INFO', color: 'bg-theme-success' },
  { key: 'DEBUG', label: 'DEBUG', color: 'bg-theme-accent' },
  { key: 'TRACE', label: 'TRACE', color: 'bg-theme-muted' },
];

const formatSize = (bytes: number): string => {
  if (bytes === 0) return '0 B';
  const k = 1024;
  const sizes = ['B', 'KB', 'MB', 'GB'];
  const i = Math.floor(Math.log(bytes) / Math.log(k));
  return parseFloat((bytes / Math.pow(k, i)).toFixed(1)) + ' ' + sizes[i];
};

export const InspectorSummary: React.FC<InspectorSummaryProps> = ({
  activeFile,
  logLevelStats,
  loading = false,
  activeLevels = [],
  onToggleLevel,
}) => {
  const [copied, setCopied] = useState(false);

  const handleCopyPath = async () => {
    if (!activeFile.path) return;
    const ok = await copyTextWithFeedback(activeFile.path, '已复制完整路径', activeFile.path);
    if (!ok) return;
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };

  const total = LEVELS.reduce((sum, l) => sum + (logLevelStats[l.key] || 0), 0);

  return (
    <div className="shrink-0 px-3 py-2.5 bg-theme-elevated border-b border-theme-subtle space-y-1.5 select-none">
      {/* 文件名 */}
      <div
        className="text-[12px] font-semibold text-theme-primary truncate"
        title={activeFile.name}
      >
        {activeFile.name}
      </div>

      {/* 完整路径 + 复制按钮 */}
      {activeFile.path && (
        <div className="flex items-center gap-1 group">
          <span
            className="text-[11px] text-theme-muted font-mono truncate flex-1"
            title={activeFile.path}
          >
            {activeFile.path}
          </span>
          <button
            onClick={handleCopyPath}
            className={`shrink-0 p-1 rounded transition-colors ${copied ? 'text-theme-success' : 'text-theme-muted opacity-0 group-hover:opacity-100 hover:text-theme-primary'}`}
            title="复制完整路径"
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
        </div>
      )}

      {/* 大小 / 总行数 */}
      <div className="flex items-center gap-3 text-[11px] text-theme-muted">
        <span className="flex items-center gap-1">
          <svg className="w-3 h-3" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path
              strokeLinecap="round"
              strokeLinejoin="round"
              strokeWidth="2"
              d="M4 7v10a2 2 0 002 2h12a2 2 0 002-2V9a2 2 0 00-2-2h-6l-2-2H6a2 2 0 00-2 2z"
            />
          </svg>
          {formatSize(activeFile.size || 0)}
        </span>
        <span className="flex items-center gap-1">
          <svg className="w-3 h-3" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path
              strokeLinecap="round"
              strokeLinejoin="round"
              strokeWidth="2"
              d="M4 6h16M4 10h16M4 14h16M4 18h16"
            />
          </svg>
          {(activeFile.lineCount || 0).toLocaleString()} 行
        </span>
      </div>

      {/* 级别分布堆叠条 / 统计加载骨架 */}
      {loading ? (
        <div data-testid="summary-skeleton" className="space-y-1">
          <div className="flex h-1.5 rounded-full overflow-hidden bg-black/20">
            <div className="h-full bg-theme-danger/40 animate-pulse" style={{ width: '30%' }} />
            <div className="h-full bg-theme-warning/40 animate-pulse" style={{ width: '45%' }} />
            <div className="h-full bg-theme-success/40 animate-pulse" style={{ width: '25%' }} />
          </div>
          <div className="flex flex-wrap gap-x-2.5 gap-y-0.5">
            {Array.from({ length: 5 }).map((_, i) => (
              <span key={i} className="flex items-center gap-1">
                <span className="w-1.5 h-1.5 rounded-full bg-theme-input opacity-60 animate-pulse" />
                <span className="h-2 w-10 bg-theme-input opacity-60 rounded animate-pulse" />
              </span>
            ))}
          </div>
        </div>
      ) : (
        <div data-testid="summary-stats" className="space-y-1">
          <div
            className="flex h-1.5 rounded-full overflow-hidden bg-black/20"
            title="级别分布（按行统计）"
          >
            {LEVELS.map((l) => {
              const count = logLevelStats[l.key] || 0;
              if (count === 0) return null;
              const selected = activeLevels.includes(String(l.key));
              return (
                <button
                  key={l.key}
                  type="button"
                  onClick={() => onToggleLevel?.(String(l.key))}
                  disabled={!onToggleLevel}
                  aria-pressed={selected}
                  className={`${l.color} h-full border-0 p-0 ${selected ? 'ring-1 ring-inset ring-white/70' : ''} ${onToggleLevel ? 'cursor-pointer' : 'cursor-default'}`}
                  style={{ width: `${(count / Math.max(total, 1)) * 100}%` }}
                  title={`${l.label}: ${count.toLocaleString()} 行${onToggleLevel ? '（点击过滤）' : ''}`}
                  aria-label={`${l.label} ${count.toLocaleString()} 行`}
                />
              );
            })}
          </div>
          <div className="flex flex-wrap gap-x-2.5 gap-y-0.5">
            {LEVELS.map((l) => {
              const count = logLevelStats[l.key] || 0;
              const selected = activeLevels.includes(String(l.key));
              return (
                <button
                  key={l.key}
                  type="button"
                  onClick={() => onToggleLevel?.(String(l.key))}
                  disabled={!onToggleLevel || count === 0}
                  aria-pressed={selected}
                  className={`flex items-center gap-1 text-[11px] rounded px-1 py-0.5 transition-colors ${
                    selected
                      ? 'bg-theme-accent/15 text-theme-primary ring-1 ring-theme-accent/40'
                      : 'text-theme-muted'
                  } ${onToggleLevel && count > 0 ? 'hover:bg-theme-hover cursor-pointer' : 'cursor-default disabled:opacity-60'}`}
                  title={
                    count > 0
                      ? `点击${selected ? '移除' : '添加'} ${l.label} 等级过滤`
                      : `${l.label} 无匹配`
                  }
                >
                  <span className={`w-1.5 h-1.5 rounded-full ${l.color}`} />
                  {l.label} {count.toLocaleString()}
                </button>
              );
            })}
          </div>
        </div>
      )}
    </div>
  );
};
