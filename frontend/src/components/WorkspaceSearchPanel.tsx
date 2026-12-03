import React, { useCallback, useEffect, useRef, useState } from 'react';
import { AlertCircle, FolderSearch, Loader2, RotateCw, Search } from 'lucide-react';
import { searchWorkspace, type WorkspaceSearchResult } from '../bridge_client';
import type { SearchConfig } from '../types';
import { HighlightedText } from './common/HighlightedText';

interface WorkspaceSearchPanelProps {
  workspaceRoot: { path: string; name: string } | null;
  onOpenResult: (path: string, line: number) => void;
}

const DEFAULT_CONFIG: SearchConfig = {
  regex: false,
  caseSensitive: false,
  wholeWord: false,
  mode: 'highlight',
};

export const WorkspaceSearchPanel: React.FC<WorkspaceSearchPanelProps> = ({
  workspaceRoot,
  onOpenResult,
}) => {
  const [query, setQuery] = useState('');
  const [config, setConfig] = useState<SearchConfig>(DEFAULT_CONFIG);
  const [result, setResult] = useState<WorkspaceSearchResult | null>(null);
  const [lastQuery, setLastQuery] = useState('');
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const seqRef = useRef(0);
  const loadingRef = useRef(false);
  const abortRef = useRef<AbortController | null>(null);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    return () => abortRef.current?.abort();
  }, []);

  useEffect(() => {
    abortRef.current?.abort();
    abortRef.current = null;
    loadingRef.current = false;
    setLoading(false);
    setResult(null);
    setLastQuery('');
    setError(null);
  }, [workspaceRoot?.path]);

  useEffect(() => {
    inputRef.current?.focus();
  }, []);

  const runSearch = useCallback(async () => {
    const target = query.trim();
    if (!workspaceRoot || !target || loadingRef.current) return;
    loadingRef.current = true;
    abortRef.current?.abort();
    const controller = new AbortController();
    abortRef.current = controller;
    const seq = ++seqRef.current;
    setLoading(true);
    setError(null);
    setLastQuery(target);
    const response = await searchWorkspace(workspaceRoot.path, target, {
      regex: config.regex,
      caseSensitive: config.caseSensitive,
      wholeWord: config.wholeWord,
      signal: controller.signal,
    });
    if (seq !== seqRef.current || controller.signal.aborted) return;
    loadingRef.current = false;
    setLoading(false);
    if (response.error) {
      setError(response.error);
      setResult(null);
      return;
    }
    setResult(response);
  }, [query, workspaceRoot, config]);

  const toggle = (key: 'caseSensitive' | 'wholeWord' | 'regex') => {
    setConfig((prev) => ({ ...prev, [key]: !prev[key] }));
  };

  if (!workspaceRoot) {
    return (
      <div className="flex-1 flex flex-col items-center justify-center text-center gap-3 px-6 text-theme-muted select-none">
        <FolderSearch size={28} className="opacity-40" />
        <div>
          <p className="text-xs font-medium text-theme-secondary">尚未打开工作区</p>
          <p className="text-[11px] mt-1 leading-relaxed">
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
          <h2 className="text-[11px] uppercase tracking-wider font-bold text-theme-secondary">
            工作区搜索
          </h2>
          <span className="text-[9px] text-theme-muted truncate max-w-[120px]">
            {workspaceRoot.name}
          </span>
        </div>

        <div className="flex items-center gap-1">
          <div className="relative flex items-center flex-1 bg-theme-input border border-theme-default rounded overflow-hidden focus-within:border-blue-500">
            <Search size={12} className="ml-2 text-theme-muted shrink-0" />
            <input
              ref={inputRef}
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === 'Enter') {
                  event.preventDefault();
                  void runSearch();
                }
              }}
              placeholder="搜索工作区日志..."
              aria-label="搜索工作区日志"
              className="w-full bg-transparent text-theme-primary text-[11px] px-2 py-1.5 outline-none placeholder:text-theme-muted"
            />
          </div>
          <button
            type="button"
            onClick={() => void runSearch()}
            disabled={!query.trim() || loading}
            className="px-2 py-1.5 rounded bg-blue-600 hover:bg-blue-500 text-white text-[10px] font-medium disabled:opacity-40 disabled:cursor-not-allowed"
          >
            搜索
          </button>
        </div>

        <div className="flex items-center gap-1 mt-1.5">
          <button
            type="button"
            aria-pressed={config.caseSensitive}
            onClick={() => toggle('caseSensitive')}
            className={`px-1.5 py-0.5 rounded text-[9px] border ${config.caseSensitive ? 'bg-blue-600 text-white border-blue-600' : 'text-theme-muted border-theme-default hover:bg-theme-hover'}`}
            title="区分大小写"
          >
            Aa
          </button>
          <button
            type="button"
            aria-pressed={config.wholeWord}
            onClick={() => toggle('wholeWord')}
            className={`px-1.5 py-0.5 rounded text-[9px] border ${config.wholeWord ? 'bg-blue-600 text-white border-blue-600' : 'text-theme-muted border-theme-default hover:bg-theme-hover'}`}
            title="全字匹配"
          >
            全字
          </button>
          <button
            type="button"
            aria-pressed={config.regex}
            onClick={() => toggle('regex')}
            className={`px-1.5 py-0.5 rounded text-[9px] border font-mono ${config.regex ? 'bg-blue-600 text-white border-blue-600' : 'text-theme-muted border-theme-default hover:bg-theme-hover'}`}
            title="正则表达式"
          >
            .*
          </button>
          <span className="ml-auto text-[9px] text-theme-muted">Ctrl/Cmd + Shift + F</span>
        </div>
      </div>

      <div className="flex-1 min-h-0 overflow-y-auto custom-scrollbar">
        {loading ? (
          <div className="flex items-center justify-center gap-2 py-10 text-[11px] text-theme-muted">
            <Loader2 size={14} className="animate-spin" /> 正在搜索工作区…
          </div>
        ) : error ? (
          <div className="m-3 rounded border border-red-500/30 bg-red-500/5 p-3 text-center">
            <AlertCircle size={16} className="mx-auto mb-2 text-red-500" />
            <p className="text-[11px] text-red-500">{error}</p>
            <button
              type="button"
              onClick={() => void runSearch()}
              className="mt-2 inline-flex items-center gap-1 px-2 py-1 rounded border border-theme-default text-[10px] text-theme-secondary hover:bg-theme-hover"
            >
              <RotateCw size={10} /> 重试
            </button>
          </div>
        ) : !lastQuery ? (
          <div className="py-10 px-4 text-center text-[11px] text-theme-muted leading-relaxed">
            输入关键词后回车，在整个工作区查找日志行。
            <br />
            结果按文件分组，点击可直接定位。
          </div>
        ) : result && result.total === 0 ? (
          <div className="py-10 text-center text-[11px] text-theme-muted">没有找到匹配</div>
        ) : result ? (
          <div className="py-1">
            <div className="px-3 py-1 text-[9px] text-theme-muted sticky top-0 bg-theme-surface z-10">
              {result.files.length} 个文件 · {result.total.toLocaleString()} 条匹配
              {result.truncated ? '（已截断）' : ''}
            </div>
            {result.files.map((file) => (
              <section key={file.path}>
                <div className="px-3 py-1 bg-theme-elevated border-y border-theme-subtle">
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[10px] font-semibold text-theme-primary truncate">
                      {file.name}
                    </span>
                    <span className="text-[9px] text-theme-muted shrink-0">
                      {file.matches.length}
                    </span>
                  </div>
                  <div className="text-[9px] text-theme-muted font-mono truncate" title={file.path}>
                    {file.path}
                  </div>
                </div>
                {file.matches.map((match, index) => (
                  <button
                    key={`${match.line}-${index}`}
                    type="button"
                    onClick={() => onOpenResult(file.path, match.line)}
                    className="w-full text-left px-3 py-1 hover:bg-theme-hover border-b border-theme-subtle/60 cursor-pointer"
                    style={{ contentVisibility: 'auto', containIntrinsicSize: 'auto 32px' }}
                    data-testid="workspace-result"
                    title={`打开 ${file.name}:${match.line}`}
                  >
                    <span className="inline-block w-10 text-[9px] text-theme-muted font-mono shrink-0">
                      {match.line}
                    </span>
                    <span className="text-[10px] text-theme-secondary font-mono break-all">
                      <HighlightedText content={match.content} query={lastQuery} config={config} />
                    </span>
                  </button>
                ))}
              </section>
            ))}
            {result.truncated && (
              <div className="px-3 py-3 text-center text-[10px] text-yellow-600 dark:text-yellow-400">
                仅显示前 {result.total.toLocaleString()} 条，请缩小工作区或关键词范围。
              </div>
            )}
          </div>
        ) : null}
      </div>
    </div>
  );
};
