/**
 * DebugOverlay - 诊断浮层
 *
 * Ctrl+Shift+D 开关。展示：
 * - 缓存命中统计（全部来源，含 level_stats）与结果缓存容量/淘汰摘要
 * - 已打开文件的会话摘要与阶段耗时
 * - 全部面板的 per-tab 搜索状态快照（词/配置/rank/匹配位置/请求序号）
 * - 来自工作区投影的最近关键事件流
 * 仅打开时渲染与轮询，刷新响应带请求代次栅栏，关闭/卸载时失效且不残留 DOM。
 */
import React, { useState, useEffect, useCallback, useRef } from 'react';
import * as Dialog from '@radix-ui/react-dialog';
import { useDialogFocusReturn } from '../hooks/useDialogFocusReturn';
import { useSearchStore } from '../store/searchStore';
import { useWorkspaceProjection } from '../store/workspaceProjection';
import { getDiagnostics } from '../bridge_client';
import type { DiagnosticsReport } from '../generated/rpc';

const MAX_VISIBLE_EVENTS = 20;

function formatCacheBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return '-';
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KiB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MiB`;
}

export const DebugOverlay: React.FC<{ visible: boolean; onClose: () => void }> = ({
  visible,
  onClose,
}) => {
  const [diag, setDiag] = useState<DiagnosticsReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [refreshing, setRefreshing] = useState(false);
  const requestSeqRef = useRef(0);
  const { captureReturnFocus, handleCloseAutoFocus } = useDialogFocusReturn();

  const activePanelId = useSearchStore((s) => s.activePanelId);
  const allTabs = useSearchStore((s) => s.tabs);
  const recentEvents = useWorkspaceProjection((s) => s.recentEvents);

  // 拉取诊断数据：仅最新请求可提交结果，避免并发刷新乱序覆盖新快照。
  const refresh = useCallback(async () => {
    const requestId = ++requestSeqRef.current;
    setRefreshing(true);
    try {
      const result = await getDiagnostics();
      if (requestId !== requestSeqRef.current) return;
      setDiag(result.report);
      setError(null);
    } catch {
      if (requestId !== requestSeqRef.current) return;
      setError('诊断数据不可用，稍后自动重试');
    } finally {
      if (requestId === requestSeqRef.current) setRefreshing(false);
    }
  }, []);

  useEffect(() => {
    if (!visible) return;
    void refresh();
    const timer = setInterval(() => {
      void refresh();
    }, 3000);
    return () => {
      clearInterval(timer);
      // 关闭/卸载时使在途响应失效，迟到结果不得写回诊断快照。
      requestSeqRef.current += 1;
    };
  }, [visible, refresh]);

  useEffect(() => {
    if (visible) return;
    requestSeqRef.current += 1;
    setRefreshing(false);
    setError(null);
    setDiag(null);
  }, [visible]);

  if (!visible) return null;

  const cacheStatMap = diag?.cacheStats;
  const cacheSources = cacheStatMap
    ? Object.entries(cacheStatMap).sort(([left], [right]) => left.localeCompare(right))
    : [];
  const panelEntries = Object.entries(allTabs).sort(
    ([left], [right]) =>
      Number(right === activePanelId) - Number(left === activePanelId) || left.localeCompare(right),
  );
  const events = recentEvents.slice(-MAX_VISIBLE_EVENTS).reverse();

  return (
    <Dialog.Root
      open={visible}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      <Dialog.Portal>
        <Dialog.Overlay className="fixed inset-0 z-[100] bg-black/40" />
        <Dialog.Content
          aria-modal="true"
          className="fixed left-1/2 top-1/2 z-[100] max-h-[80vh] w-[720px] max-w-[calc(100vw-2rem)] -translate-x-1/2 -translate-y-1/2 overflow-y-auto rounded-lg border border-theme-default bg-theme-surface p-4 shadow-2xl select-text custom-scrollbar focus:outline-none text-theme-primary"
          onOpenAutoFocus={captureReturnFocus}
          onCloseAutoFocus={handleCloseAutoFocus}
        >
          <Dialog.Description className="sr-only">
            缓存命中统计、结果缓存容量、管线阶段耗时、全部面板搜索状态与最近诊断事件
          </Dialog.Description>
          <div className="flex items-center justify-between mb-3">
            <Dialog.Title asChild>
              <h2 className="text-[12px] uppercase tracking-wider font-bold opacity-70">
                Debug Overlay (Ctrl+Shift+D)
              </h2>
            </Dialog.Title>
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={refresh}
                className="text-[11px] px-2 py-0.5 bg-theme-input rounded hover:bg-theme-hover cursor-pointer"
              >
                {refreshing ? '刷新中...' : '刷新'}
              </button>
              <Dialog.Close asChild>
                <button
                  type="button"
                  className="text-[11px] px-2 py-0.5 bg-theme-input rounded hover:bg-theme-danger/30 cursor-pointer"
                >
                  关闭
                </button>
              </Dialog.Close>
            </div>
          </div>

          {error && (
            <div
              role="status"
              className="mb-3 rounded border border-theme-warning/40 bg-theme-warning/10 px-2 py-1 text-[11px] text-theme-warning"
            >
              {error}
            </div>
          )}

          {/* 缓存命中统计与容量 */}
          <div className="mb-4">
            <div className="text-[11px] opacity-50 uppercase font-bold mb-2">缓存命中统计</div>
            {diag ? (
              <>
                {diag && (
                  <div className="mb-1 text-[11px] font-mono text-theme-muted">
                    缓存条目 {diag.cacheEntries} · 已用 {formatCacheBytes(diag.cacheUsedBytes)} ·
                    容量 {formatCacheBytes(diag.cacheCapacityBytes)} · 淘汰 {diag.cacheEvictions}
                  </div>
                )}
                <table className="w-full text-[11px] font-mono">
                  <thead>
                    <tr className="text-theme-muted">
                      <th className="text-left py-1">缓存</th>
                      <th className="text-right">内存命中</th>
                      <th className="text-right">原生重算</th>
                      <th className="text-right">命中率</th>
                    </tr>
                  </thead>
                  <tbody>
                    {cacheSources.map(([label, entry]) => {
                      const hit = entry.memoryHit;
                      const computed = entry.computed;
                      const total = hit + computed;
                      return (
                        <tr key={label}>
                          <td className="py-0.5">{label}</td>
                          <td className="text-right">{hit}</td>
                          <td className="text-right">{computed}</td>
                          <td className="text-right text-theme-success">
                            {total > 0 ? `${Math.round((hit / total) * 100)}%` : '-'}
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </>
            ) : (
              <div className="text-[11px] text-theme-muted">
                {error ? '暂无诊断数据' : '加载中...'}
              </div>
            )}
          </div>

          {/* 会话摘要与阶段耗时 */}
          <div className="mb-4">
            <div className="text-[11px] opacity-50 uppercase font-bold mb-2">
              管线阶段耗时 / 会话 (ms)
            </div>
            {diag && diag.sessions.length > 0 ? (
              <table className="w-full text-[11px] font-mono">
                <thead>
                  <tr className="text-theme-muted">
                    <th className="text-left py-1">文件</th>
                    <th className="text-right">可见行</th>
                    <th className="text-right">匹配</th>
                    <th className="text-left">状态</th>
                  </tr>
                </thead>
                <tbody>
                  {diag.sessions.map((session) => (
                    <tr key={session.fileId}>
                      <td className="py-0.5 truncate max-w-[200px]" title={session.sessionId}>
                        {session.fileId}
                      </td>
                      <td className="text-right">{session.visibleLen}</td>
                      <td className="text-right">{session.matchCount}</td>
                      <td>{session.watchState}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            ) : (
              <div className="text-[11px] text-theme-muted">暂无会话数据</div>
            )}
            {diag && diag.stageTimings.length > 0 && (
              <div className="mt-2 max-h-40 overflow-y-auto custom-scrollbar">
                <table className="w-full text-[11px] font-mono">
                  <thead>
                    <tr className="text-theme-muted">
                      <th className="text-left py-1">阶段</th>
                      <th className="text-left">文件</th>
                      <th className="text-right">耗时 (ms)</th>
                    </tr>
                  </thead>
                  <tbody>
                    {diag.stageTimings
                      .slice(-16)
                      .reverse()
                      .map((timing, index) => (
                        <tr key={`${timing.stage}-${timing.fileId ?? ''}-${index}`}>
                          <td className="py-0.5">{timing.stage}</td>
                          <td className="truncate max-w-[160px]">{timing.fileId ?? '-'}</td>
                          <td className="text-right">{timing.durationMs}</td>
                        </tr>
                      ))}
                  </tbody>
                </table>
              </div>
            )}
          </div>

          {/* per-tab 搜索状态快照（全部面板） */}
          <div className="mb-4">
            <div className="text-[11px] opacity-50 uppercase font-bold mb-2">
              当前面板搜索状态 (per-tab)
            </div>
            {panelEntries.length === 0 ? (
              <div className="text-[11px] font-mono text-theme-muted">(无面板搜索状态)</div>
            ) : (
              <div className="text-[11px] font-mono space-y-2" aria-label="全部面板搜索状态">
                {panelEntries.map(([panelId, tab]) => (
                  <div
                    key={panelId}
                    data-panel-search-state={panelId}
                    className={`rounded border px-2 py-1 ${
                      panelId === activePanelId
                        ? 'border-theme-accent/50 bg-theme-accent/5'
                        : 'border-theme-subtle'
                    }`}
                  >
                    <div>
                      <span className="text-theme-accent-text">{panelId}</span>
                      {panelId === activePanelId && (
                        <span className="ml-1 text-theme-muted">(active)</span>
                      )}
                    </div>
                    <div>
                      query:{' '}
                      <span className="text-theme-warning">
                        {tab.query ? `"${tab.query}"` : '(空)'}
                      </span>
                    </div>
                    <div>
                      config:{' '}
                      <span className="text-theme-success">{JSON.stringify(tab.config)}</span>
                    </div>
                    <div>
                      rank: <span className="text-theme-violet">{tab.currentMatchRank}</span> ·
                      index: <span className="text-theme-violet">{tab.currentMatchIndex}</span> ·
                      searching: <span className="text-theme-cyan">{String(tab.isSearching)}</span>{' '}
                      · seq:{' '}
                      <span>
                        {tab.consumedSeq}/{tab.requestSeq}
                      </span>
                    </div>
                    <div>
                      findVisible:{' '}
                      <span className="text-theme-cyan">{String(tab.isFindVisible)}</span>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>

          {/* 事件流 */}
          <div>
            <div className="text-[11px] opacity-50 uppercase font-bold mb-2">事件流</div>
            <div className="text-[11px] font-mono text-theme-secondary max-h-32 overflow-y-auto custom-scrollbar space-y-0.5">
              {events.length === 0 ? (
                <div className="text-theme-muted">暂无事件</div>
              ) : (
                events.map((event) => (
                  <div key={event.sequence}>{`#${event.sequence} ${event.summary}`}</div>
                ))
              )}
            </div>
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
};
