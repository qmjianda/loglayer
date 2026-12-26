/**
 * DebugOverlay - 诊断浮层
 *
 * Ctrl+Shift+D 开关。展示：
 * - 缓存命中统计（内存复用/原生重算，来源可区分）
 * - 已打开文件的会话摘要与阶段耗时
 * - per-tab 搜索状态快照（词/配置/rank/匹配数）
 * 仅挂载时渲染，关闭不残留 DOM，不影响主界面。
 */
import React, { useState, useEffect, useCallback } from 'react';
import * as Dialog from '@radix-ui/react-dialog';
import { useDialogFocusReturn } from '../hooks/useDialogFocusReturn';
import { useSearchStore, selectActiveTab } from '../store/searchStore';
import { getDiagnostics } from '../bridge_client';
import type { DiagnosticsReport } from '../generated/rpc';

export const DebugOverlay: React.FC<{ visible: boolean; onClose: () => void }> = ({
  visible,
  onClose,
}) => {
  const [diag, setDiag] = useState<DiagnosticsReport | null>(null);
  const [events, setEvents] = useState<string[]>([]);
  const [refreshing, setRefreshing] = useState(false);
  const { captureReturnFocus, handleCloseAutoFocus } = useDialogFocusReturn();

  const activeTab = useSearchStore(selectActiveTab);
  const activePanelId = useSearchStore((s) => s.activePanelId);

  // 拉取诊断数据
  const refresh = useCallback(async () => {
    setRefreshing(true);
    try {
      const result = await getDiagnostics();
      setDiag(result.report);
    } catch {
      // 忽略（诊断数据不可用时保持现状）
    } finally {
      setRefreshing(false);
    }
  }, []);

  useEffect(() => {
    if (visible) {
      refresh();
      const timer = setInterval(refresh, 3000); // 3s 轮询
      return () => clearInterval(timer);
    }
  }, [visible, refresh]);

  // 记录最近事件（本地收集：打开/刷新）
  useEffect(() => {
    if (visible) {
      setEvents((prev) =>
        [`[${new Date().toLocaleTimeString()}] overlay opened`, ...prev].slice(0, 20),
      );
    }
  }, [visible]);

  if (!visible) return null;

  const stats = diag?.cacheStats;
  const pipeline = stats?.pipeline;
  const search = stats?.search;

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
            缓存命中统计、管线阶段耗时与当前面板搜索状态诊断信息
          </Dialog.Description>
          <div className="flex items-center justify-between mb-3">
            <Dialog.Title asChild>
              <h2 className="text-[12px] uppercase tracking-wider font-bold opacity-70">
                Debug Overlay (Ctrl+Shift+D)
              </h2>
            </Dialog.Title>
            <div className="flex items-center gap-2">
              <button
                onClick={refresh}
                className="text-[11px] px-2 py-0.5 bg-theme-input rounded hover:bg-theme-hover cursor-pointer"
              >
                {refreshing ? '刷新中...' : '刷新'}
              </button>
              <Dialog.Close asChild>
                <button className="text-[11px] px-2 py-0.5 bg-theme-input rounded hover:bg-theme-danger/30 cursor-pointer">
                  关闭
                </button>
              </Dialog.Close>
            </div>
          </div>

          {/* 缓存命中统计 */}
          <div className="mb-4">
            <div className="text-[11px] opacity-50 uppercase font-bold mb-2">缓存命中统计</div>
            {stats ? (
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
                  {[
                    ['pipeline', pipeline],
                    ['search', search],
                  ].map(([label, item]) => {
                    const entry = item as { memoryHit: number; computed: number } | undefined;
                    const hit = entry?.memoryHit ?? 0;
                    const computed = entry?.computed ?? 0;
                    const total = hit + computed;
                    return (
                      <tr key={label as string}>
                        <td className="py-0.5">{label as string}</td>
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
            ) : (
              <div className="text-[11px] text-theme-muted">加载中...</div>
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

          {/* per-tab 搜索状态快照 */}
          <div className="mb-4">
            <div className="text-[11px] opacity-50 uppercase font-bold mb-2">
              当前面板搜索状态 (per-tab)
            </div>
            <div className="text-[11px] font-mono space-y-0.5">
              <div>
                activePanelId:{' '}
                <span className="text-theme-accent-text">{activePanelId ?? '(none)'}</span>
              </div>
              <div>
                query:{' '}
                <span className="text-theme-warning">
                  {activeTab?.query ? `"${activeTab.query}"` : '(空)'}
                </span>
              </div>
              <div>
                config:{' '}
                <span className="text-theme-success">{JSON.stringify(activeTab?.config)}</span>
              </div>
              <div>
                rank: <span className="text-theme-violet">{activeTab?.currentMatchRank}</span>
              </div>
              <div>
                findVisible:{' '}
                <span className="text-theme-cyan">{String(activeTab?.isFindVisible)}</span>
              </div>
            </div>
          </div>

          {/* 事件流 */}
          <div>
            <div className="text-[11px] opacity-50 uppercase font-bold mb-2">事件流</div>
            <div className="text-[11px] font-mono text-theme-secondary max-h-32 overflow-y-auto custom-scrollbar space-y-0.5">
              {events.map((e, i) => (
                <div key={i}>{e}</div>
              ))}
            </div>
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
};
