import React from 'react';
import { Keyboard, Settings } from 'lucide-react';
import { usePluginWidgets, type WidgetRenderInput } from '../hooks/usePluginWidgets';
import { renderWidgetWithIsolation } from '../rendering/registry';
import { formatShortcut } from '../constants/shortcuts';
import {
  FILE_LOADING_MESSAGE,
  formatOperationStatus,
  getOperationStatusMessage,
} from '../constants/statusMessages';
import {
  AUTO_ENCODING_VALUE,
  ENCODING_OPTIONS,
  encodingSourceLabel,
  type EncodingOption,
} from '../constants/encodings';

export interface SelectionStats {
  lines: number;
  chars: number;
}

interface StatusBarProps {
  lines: number;
  totalLines: number;
  size: number;
  isProcessing?: boolean;
  isLayerProcessing?: boolean;
  isSearching?: boolean;
  operationStatus?: { op: string; progress: number; error?: string } | null;
  searchMatchCount?: number;
  /** 当前可见集合中的隐藏段数量（展开/折叠不变）；>0 时显示「隐藏 N 段」 */
  hiddenRunCount?: number;
  currentLine?: number;
  selectionStats?: SelectionStats | null;
  hasActiveFile?: boolean;
  pendingCliFiles?: number;
  isWatching?: boolean;
  hasNewContent?: boolean;
  watchState?: 'ready' | 'updating' | 'unavailable';
  encoding?: string;
  encodingLabel?: string;
  encodingSource?: string;
  encodingOptions?: EncodingOption[];
  onEncodingChange?: (encoding: string) => void | Promise<boolean>;
  onGoToLine?: () => void;
  onOpenSettings?: () => void;
  onOpenShortcuts?: () => void;
}

export const StatusBar: React.FC<StatusBarProps> = ({
  lines,
  totalLines,
  size,
  isProcessing,
  isLayerProcessing,
  isSearching,
  operationStatus,
  searchMatchCount,
  hiddenRunCount = 0,
  currentLine,
  selectionStats,
  hasActiveFile = false,
  pendingCliFiles,
  isWatching,
  hasNewContent,
  watchState,
  encoding,
  encodingLabel,
  encodingSource,
  encodingOptions = ENCODING_OPTIONS,
  onEncodingChange,
  onGoToLine,
  onOpenSettings,
  onOpenShortcuts,
}) => {
  const { widgets, widgetData } = usePluginWidgets('statusbar');

  const isManualEncoding = encodingSource === 'user' && Boolean(encoding);
  const encodingSelectValue = isManualEncoding && encoding ? encoding : AUTO_ENCODING_VALUE;
  const autoOptionLabel =
    isManualEncoding || !encodingLabel ? '自动检测' : `自动检测 (${encodingLabel})`;
  const encodingTitle = `编码：${encodingLabel ?? 'UTF-8'}（${encodingSourceLabel(encodingSource)}）`;

  const handleEncodingChange = async (event: React.ChangeEvent<HTMLSelectElement>) => {
    const next = event.target.value;
    const previous = encodingSelectValue;
    const result = onEncodingChange?.(next);
    if (result && typeof (result as Promise<boolean>).then === 'function') {
      const ok = await (result as Promise<boolean>);
      if (!ok) event.target.value = previous;
    }
  };

  const formatSize = (bytes: number) => {
    if (bytes === 0) return '0 B';
    const k = 1024;
    const sizes = ['B', 'KB', 'MB', 'GB'];
    const i = Math.floor(Math.log(bytes) / Math.log(k));
    return parseFloat((bytes / Math.pow(k, i)).toFixed(1)) + ' ' + sizes[i];
  };

  const getStatusMessage = () => {
    if (operationStatus) {
      return formatOperationStatus(operationStatus);
    }
    if (isLayerProcessing && isProcessing) return `${getOperationStatusMessage('other')}...`;
    if (isProcessing) return `${getOperationStatusMessage('indexing')}...`;
    if (isLayerProcessing) return `${getOperationStatusMessage('other')}...`;
    if (isSearching) return `${getOperationStatusMessage('searching')}...`;
    if (pendingCliFiles && pendingCliFiles > 0)
      return `${FILE_LOADING_MESSAGE}... (${pendingCliFiles} 个待处理)`;
    return '就绪';
  };

  const busy =
    isProcessing ||
    isLayerProcessing ||
    isSearching ||
    Boolean(operationStatus && !operationStatus.error);

  const gotoTitle = `跳转到行 (${formatShortcut('Mod+G').replace(/\s*\+\s*/g, '+')})`;

  return (
    <div className="h-6 bg-theme-elevated text-theme-primary border-t border-theme-subtle flex items-center justify-between px-3 text-[12px] font-medium leading-none shrink-0 transition-colors duration-300 overflow-hidden">
      <div className="flex items-center space-x-4 min-w-0 flex-1 overflow-hidden whitespace-nowrap">
        <div className="flex items-center space-x-1.5 px-1 rounded shrink-0">
          {busy ? (
            <svg
              className="w-3.5 h-3.5 animate-spin"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              strokeWidth="3"
              aria-hidden="true"
            >
              <path
                d="M12 2v4m0 12v4M4.93 4.93l2.83 2.83m8.48 8.48l2.83 2.83M2 12h4m12 0h4M4.93 19.07l2.83-2.83m8.48-8.48l2.83-2.83"
                strokeLinecap="round"
              />
            </svg>
          ) : (
            <svg
              className="w-3.5 h-3.5 text-theme-success"
              fill="none"
              stroke="currentColor"
              viewBox="0 0 24 24"
              strokeWidth="3"
              aria-hidden="true"
            >
              <path strokeLinecap="round" strokeLinejoin="round" d="M5 13l4 4L19 7" />
            </svg>
          )}
          <span className="font-bold tracking-tight whitespace-nowrap">{getStatusMessage()}</span>
        </div>

        {isWatching && (
          <div className="flex items-center space-x-1.5 text-theme-success">
            <span className="relative flex h-2 w-2">
              <span className="animate-ping absolute inline-flex h-full w-full rounded-full bg-theme-success opacity-75"></span>
              <span className="relative inline-flex rounded-full h-2 w-2 bg-theme-success"></span>
            </span>
            <span className="text-xs">
              {watchState === 'unavailable'
                ? '暂无法更新'
                : watchState === 'updating'
                  ? '日志更新中'
                  : hasNewContent
                    ? '新内容可用'
                    : '监视中'}
            </span>
          </div>
        )}

        <div className="hidden sm:flex items-center space-x-1">
          {widgets.map((w) => {
            const data = widgetData[w.type];
            if (!data) return null;

            const input: WidgetRenderInput = { data, config: w.config, widget: w };
            const rendered = renderWidgetWithIsolation(w.renderer_id, input);

            const text = rendered?.text ?? data.text ?? w.display_name;
            const color = rendered?.color ?? data.color;
            const tooltip = rendered?.tooltip ?? data.tooltip ?? w.display_name;
            const className = rendered?.className;

            return (
              <div
                key={w.type}
                className={`flex items-center space-x-1 px-2 py-0.5 rounded hover:bg-theme-hover cursor-help transition-colors border-x border-theme-subtle${className ? ` ${className}` : ''}`}
                title={tooltip}
                style={color ? { color } : undefined}
              >
                <span className="font-medium whitespace-nowrap">{text}</span>
              </div>
            );
          })}
        </div>

        {hasActiveFile && (
          <div className="px-1 opacity-80 shrink-0 hidden sm:block">
            <select
              aria-label="文件编码"
              title={encodingTitle}
              value={encodingSelectValue}
              onChange={handleEncodingChange}
              className="bg-transparent text-theme-primary text-[12px] leading-none cursor-pointer outline-none hover:bg-theme-hover rounded px-1 py-0.5"
            >
              <option value={AUTO_ENCODING_VALUE}>{autoOptionLabel}</option>
              {encodingOptions.map((option) => (
                <option key={option.value} value={option.value}>
                  {option.label}
                </option>
              ))}
            </select>
          </div>
        )}
      </div>

      <div className="hidden sm:flex items-center space-x-3 shrink-0 whitespace-nowrap">
        {searchMatchCount !== undefined && searchMatchCount > 0 && (
          <div className="flex bg-theme-warning/20 px-1.5 py-0.5 rounded text-theme-primary border border-theme-warning/30 items-center space-x-1">
            <svg className="w-3 h-3" fill="currentColor" viewBox="0 0 20 20" aria-hidden="true">
              <path
                fillRule="evenodd"
                d="M8 4a4 4 0 100 8 4 4 0 000-8zM2 8a6 6 0 1110.89 3.476l4.817 4.817a1 1 0 01-1.414 1.414l-4.816-4.816A6 6 0 012 8z"
                clipRule="evenodd"
              />
            </svg>
            <span>{searchMatchCount.toLocaleString()} 条匹配</span>
          </div>
        )}

        {selectionStats && selectionStats.chars > 0 && (
          <div className="px-1.5 py-0.5 rounded bg-theme-accent/15 text-theme-primary border border-theme-accent/20">
            已选 {selectionStats.lines} 行 · {selectionStats.chars} 字符
          </div>
        )}

        {hasActiveFile && (
          <div className="opacity-90 font-mono" data-testid="status-line-counts">
            {lines === totalLines ? (
              <span>{(() => `${(Number(totalLines) || 0).toLocaleString()} 行`)()}</span>
            ) : (
              <>
                <span>{(Number(lines) || 0).toLocaleString()}</span>
                <span className="mx-1 opacity-50">/</span>
                <span className="opacity-70">{(Number(totalLines) || 0).toLocaleString()}</span>
              </>
            )}
          </div>
        )}

        {hasActiveFile && hiddenRunCount > 0 && (
          <div className="opacity-90 font-mono whitespace-nowrap" data-testid="status-hidden-runs">
            隐藏 {hiddenRunCount.toLocaleString()} 段
          </div>
        )}

        {hasActiveFile && (
          <div className="opacity-90 hidden sm:block">{(() => `大小：${formatSize(size)}`)()}</div>
        )}

        {hasActiveFile && (
          <button
            type="button"
            onClick={onGoToLine}
            className="hover:bg-theme-hover px-1 py-0.5 cursor-pointer rounded transition-colors font-mono whitespace-nowrap"
            title={gotoTitle}
            aria-label={gotoTitle}
          >
            {currentLine != null ? `行 ${currentLine}` : '跳转到行'}
          </button>
        )}

        <div className="flex items-center space-x-1 ml-2">
          {onOpenShortcuts && (
            <button
              onClick={onOpenShortcuts}
              className="hover:bg-theme-hover p-1 rounded transition-colors opacity-70 hover:opacity-100"
              title="键盘快捷键"
              aria-label="键盘快捷键"
            >
              <Keyboard size={12} />
            </button>
          )}
          {onOpenSettings && (
            <button
              onClick={onOpenSettings}
              className="hover:bg-theme-hover p-1 rounded transition-colors opacity-70 hover:opacity-100"
              title="设置"
              aria-label="设置"
            >
              <Settings size={12} />
            </button>
          )}
        </div>
      </div>
    </div>
  );
};
