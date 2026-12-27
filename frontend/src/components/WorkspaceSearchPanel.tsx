import React, { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { AlertCircle, FolderSearch, Loader2, RotateCw, Search } from 'lucide-react';
import { searchWorkspace } from '../bridge_client';
import type { SearchConfig } from '../types';
import { useWorkspaceSearchStore } from '../store/workspaceSearchStore';
import { HighlightedText } from './common/HighlightedText';

interface WorkspaceSearchPanelProps {
  workspaceRoot: { path: string; name: string } | null;
  onOpenResult: (path: string, line: number, query: string, config: SearchConfig) => void;
}

export const WorkspaceSearchPanel: React.FC<WorkspaceSearchPanelProps> = ({
  workspaceRoot,
  onOpenResult,
}) => {
  const rootPath = workspaceRoot?.path ?? null;
  const query = useWorkspaceSearchStore((state) => state.query);
  const config = useWorkspaceSearchStore((state) => state.config);
  const result = useWorkspaceSearchStore((state) => state.result);
  const lastQuery = useWorkspaceSearchStore((state) => state.lastQuery);
  const lastConfig = useWorkspaceSearchStore((state) => state.lastConfig);
  const error = useWorkspaceSearchStore((state) => state.error);
  const ensureRoot = useWorkspaceSearchStore((state) => state.ensureRoot);
  const setQuery = useWorkspaceSearchStore((state) => state.setQuery);
  const setConfig = useWorkspaceSearchStore((state) => state.setConfig);
  const beginSearch = useWorkspaceSearchStore((state) => state.beginSearch);
  const applyResult = useWorkspaceSearchStore((state) => state.applyResult);
  const applyError = useWorkspaceSearchStore((state) => state.applyError);
  const [loading, setLoading] = useState(false);
  const seqRef = useRef(0);
  const loadingRef = useRef(false);
  const abortRef = useRef<AbortController | null>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const resultsRef = useRef<HTMLDivElement>(null);
  // 当前键盘焦点所在结果（roving tabindex：仅一项可 Tab 进入，方向键移动）
  const [activeResultIndex, setActiveResultIndex] = useState(0);

  useEffect(() => {
    return () => abortRef.current?.abort();
  }, []);

  // 根目录变化才重置；组件卸载/视图切换保留当前工作区状态。
  // 用 layout effect 在绘制前清掉旧工作区结果，避免切换瞬间闪出旧数据。
  useLayoutEffect(() => {
    ensureRoot(rootPath);
    abortRef.current?.abort();
    abortRef.current = null;
    loadingRef.current = false;
    setLoading(false);
  }, [rootPath, ensureRoot]);

  useEffect(() => {
    inputRef.current?.focus();
  }, []);

  const runSearch = useCallback(async () => {
    const target = query.trim();
    if (!rootPath || !target || loadingRef.current) return;
    loadingRef.current = true;
    abortRef.current?.abort();
    const controller = new AbortController();
    abortRef.current = controller;
    const seq = ++seqRef.current;
    setLoading(true);
    beginSearch(rootPath, target, config);
    const response = await searchWorkspace(rootPath, target, {
      regex: config.regex,
      caseSensitive: config.caseSensitive,
      wholeWord: config.wholeWord,
      signal: controller.signal,
    });
    if (seq !== seqRef.current || controller.signal.aborted) return;
    loadingRef.current = false;
    setLoading(false);
    if (response.error) {
      applyError(rootPath, response.error);
      return;
    }
    applyResult(rootPath, response);
  }, [query, rootPath, config, beginSearch, applyResult, applyError]);

  const toggle = (key: 'caseSensitive' | 'wholeWord' | 'regex') => {
    setConfig({ [key]: !config[key] });
  };

  // 每个文件在扁平结果列表中的起始序号（用于键盘导航与 roving tabindex）
  const resultIndexBase = useMemo(() => {
    const base = new Map<string, number>();
    let offset = 0;
    for (const file of result?.files ?? []) {
      base.set(file.path, offset);
      offset += file.matches.length;
    }
    return base;
  }, [result]);

  useEffect(() => {
    setActiveResultIndex(0);
  }, [result]);

  const focusResult = useCallback((index: number) => {
    const container = resultsRef.current;
    if (!container) return;
    const buttons = container.querySelectorAll<HTMLButtonElement>(
      '[data-testid="workspace-result"]',
    );
    if (buttons.length === 0) return;
    const next = Math.max(0, Math.min(buttons.length - 1, index));
    setActiveResultIndex(next);
    const button = buttons[next];
    button?.focus();
    button?.scrollIntoView?.({ block: 'nearest' });
  }, []);

  const handleResultKeyDown = useCallback(
    (event: React.KeyboardEvent, index: number) => {
      if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) return;
      event.preventDefault();
      if (event.key === 'ArrowDown') focusResult(index + 1);
      else if (event.key === 'ArrowUp') focusResult(index - 1);
      else if (event.key === 'Home') focusResult(0);
      else focusResult(Number.MAX_SAFE_INTEGER);
    },
    [focusResult],
  );

  if (!workspaceRoot) {
    return (
      <div className="flex-1 flex flex-col items-center justify-center text-center gap-3 px-6 text-theme-muted select-none">
        <FolderSearch size={28} className="opacity-40" />
        <div>
          <p className="text-xs font-medium text-theme-secondary">尚未打开工作区</p>
          <p className="text-[12px] mt-1 leading-relaxed">
            先从资源管理器打开一个文件夹，再在整个工作区搜索日志。
          </p>
        </div>
      </div>
    );
  }

  return (
    <div className="flex-1 flex flex-col min-h-0">
      <div className="p-3 border-b border-theme-subtle shrink-0">
        <div className="flex items-center justify-between mb-2">
          <h2 className="text-[12px] uppercase tracking-wider font-bold text-theme-secondary">
            工作区搜索
          </h2>
          <span className="text-[11px] text-theme-muted truncate max-w-[120px]">
            {workspaceRoot.name}
          </span>
        </div>

        <div className="flex items-center gap-1">
          <div className="relative flex items-center flex-1 bg-theme-input border border-theme-default rounded overflow-hidden focus-within:border-theme-accent">
            <Search size={12} className="ml-2 text-theme-muted shrink-0" />
            <input
              ref={inputRef}
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === 'Enter') {
                  event.preventDefault();
                  void runSearch();
                  return;
                }
                // 从输入框直接进入结果列表（标准搜索交互）
                if (event.key === 'ArrowDown' && !loading && result && result.files.length > 0) {
                  event.preventDefault();
                  focusResult(activeResultIndex);
                }
              }}
              placeholder="搜索工作区日志..."
              aria-label="搜索工作区日志"
              className="w-full bg-transparent text-theme-primary text-[12px] px-2 py-1.5 outline-none placeholder:text-theme-muted"
            />
          </div>
          <button
            type="button"
            onClick={() => void runSearch()}
            disabled={!query.trim() || loading}
            className="px-2 py-1.5 rounded bg-theme-accent-strong hover:brightness-90 text-white text-[11px] font-medium disabled:opacity-40 disabled:cursor-not-allowed"
          >
            搜索
          </button>
        </div>

        <div className="flex items-center gap-1 mt-1.5">
          <button
            type="button"
            aria-pressed={config.caseSensitive}
            onClick={() => toggle('caseSensitive')}
            className={`px-1.5 py-0.5 rounded text-[11px] border ${config.caseSensitive ? 'bg-theme-accent-strong text-white border-theme-accent-strong' : 'text-theme-muted border-theme-default hover:bg-theme-hover'}`}
            title="区分大小写"
          >
            Aa
          </button>
          <button
            type="button"
            aria-pressed={config.wholeWord}
            onClick={() => toggle('wholeWord')}
            className={`px-1.5 py-0.5 rounded text-[11px] border ${config.wholeWord ? 'bg-theme-accent-strong text-white border-theme-accent-strong' : 'text-theme-muted border-theme-default hover:bg-theme-hover'}`}
            title="全字匹配"
          >
            全字
          </button>
          <button
            type="button"
            aria-pressed={config.regex}
            onClick={() => toggle('regex')}
            className={`px-1.5 py-0.5 rounded text-[11px] border font-mono ${config.regex ? 'bg-theme-accent-strong text-white border-theme-accent-strong' : 'text-theme-muted border-theme-default hover:bg-theme-hover'}`}
            title="正则表达式"
          >
            .*
          </button>
          <span className="ml-auto text-[11px] text-theme-muted">Ctrl/Cmd + Shift + F</span>
        </div>
      </div>

      <div ref={resultsRef} className="flex-1 min-h-0 overflow-y-auto custom-scrollbar">
        {loading ? (
          <div className="flex items-center justify-center gap-2 py-10 text-[12px] text-theme-muted">
            <Loader2 size={14} className="animate-spin" /> 正在搜索工作区…
          </div>
        ) : error ? (
          <div className="m-3 rounded border border-theme-danger/30 bg-theme-danger/5 p-3 text-center">
            <AlertCircle size={16} className="mx-auto mb-2 text-theme-danger" />
            <p className="text-[12px] text-theme-danger">{error}</p>
            <button
              type="button"
              onClick={() => void runSearch()}
              className="mt-2 inline-flex items-center gap-1 px-2 py-1 rounded border border-theme-default text-[11px] text-theme-secondary hover:bg-theme-hover"
            >
              <RotateCw size={10} /> 重试
            </button>
          </div>
        ) : !lastQuery ? (
          <div className="py-10 px-4 text-center text-[12px] text-theme-muted leading-relaxed">
            输入关键词后回车，在整个工作区查找日志行。
            <br />
            结果按文件分组，点击可直接定位。
          </div>
        ) : result && result.total === 0 ? (
          <div className="py-10 px-4 text-center text-[12px] text-theme-muted">
            <div>没有找到匹配</div>
            {result.truncated && (
              <div className="mt-2 text-[11px] text-theme-warning">
                部分文件未搜索，结果可能不完整，请缩小工作区范围。
              </div>
            )}
          </div>
        ) : result ? (
          <div className="py-1">
            <div className="px-3 py-1 text-[11px] text-theme-muted sticky top-0 bg-theme-surface z-10">
              {result.files.length} 个文件 · {result.total.toLocaleString()} 条匹配
              {result.truncated ? '（已截断）' : ''}
            </div>
            {result.files.map((file) => (
              <section key={file.path}>
                <div className="px-3 py-1 bg-theme-elevated border-y border-theme-subtle">
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[11px] font-semibold text-theme-primary truncate">
                      {file.name}
                    </span>
                    <span className="text-[11px] text-theme-muted shrink-0">
                      {file.matches.length}
                    </span>
                  </div>
                  <div
                    className="text-[11px] text-theme-muted font-mono truncate"
                    title={file.path}
                  >
                    {file.path}
                  </div>
                </div>
                {file.matches.map((match, index) => {
                  const globalIndex = (resultIndexBase.get(file.path) ?? 0) + index;
                  return (
                    <button
                      key={`${match.line}-${index}`}
                      type="button"
                      onClick={() => onOpenResult(file.path, match.line, lastQuery, lastConfig)}
                      className="w-full text-left px-3 py-1 hover:bg-theme-hover border-b border-theme-subtle/60 cursor-pointer focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-theme-accent focus-visible:ring-inset"
                      style={{ contentVisibility: 'auto', containIntrinsicSize: 'auto 32px' }}
                      data-testid="workspace-result"
                      tabIndex={globalIndex === activeResultIndex ? 0 : -1}
                      onFocus={() => setActiveResultIndex(globalIndex)}
                      onKeyDown={(event) => handleResultKeyDown(event, globalIndex)}
                      aria-label={`打开 ${file.name} 第 ${match.line} 行`}
                      title={`打开 ${file.name}:${match.line}`}
                    >
                      <span className="inline-block w-10 text-[11px] text-theme-muted font-mono shrink-0">
                        {match.line}
                      </span>
                      <span className="text-[11px] text-theme-secondary font-mono break-all">
                        <HighlightedText
                          content={match.content}
                          query={lastQuery}
                          config={lastConfig}
                        />
                      </span>
                    </button>
                  );
                })}
              </section>
            ))}
            {result.truncated && (
              <div className="px-3 py-3 text-center text-[11px] text-theme-warning">
                仅显示前 {result.total.toLocaleString()} 条，请缩小工作区或关键词范围。
              </div>
            )}
          </div>
        ) : null}
      </div>
    </div>
  );
};
