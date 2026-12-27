/**
 * SearchResultsPanel - 搜索结果列表
 *
 * 按 rank 分批请求匹配行（visual index + 预览内容 + 隐藏标记），
 * 使用 Virtuoso 虚拟化，滚动到底部时按需加载下一页。
 */
import { logger } from '../utils/logger';
import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Virtuoso, VirtuosoHandle } from 'react-virtuoso';
import { RotateCw } from 'lucide-react';
import { getSearchResultsPage } from '../bridge_client';
import { SkeletonRows } from './common/SkeletonRows';
import { HighlightedText } from './common/HighlightedText';
import type { SearchConfig } from '../types';

interface SearchResultsPanelProps {
  fileId: string | null;
  query: string;
  matchCount: number;
  currentRank: number;
  searchConfig?: SearchConfig;
  /** 后端处理结果更新版本号；可见行集/内容变化时递增以刷新 hidden 与预览 */
  pipelineRevision?: number;
  /** 折叠布局修订号：有效匹配随展开/折叠变化时刷新结果列表 */
  layoutRevision?: number;
  /** 点击匹配：传出匹配 rank（由上层解析物理行，必要时自动展开隐藏段并跳转） */
  onJumpToRank: (rank: number) => void;
}

interface ResultRow {
  rank: number;
  line: string;
  visualIndex: number;
  hidden: boolean;
}

const PAGE_SIZE = 50;

const ResultLine: React.FC<{ line: string; query: string; config: SearchConfig }> = ({
  line,
  query,
  config,
}) => <HighlightedText content={line} query={query} config={config} />;

export const SearchResultsPanel: React.FC<SearchResultsPanelProps> = ({
  fileId,
  query,
  matchCount,
  currentRank,
  searchConfig,
  pipelineRevision = 0,
  layoutRevision = 0,
  onJumpToRank,
}) => {
  const [results, setResults] = useState<ResultRow[]>([]);
  const [loadedCount, setLoadedCount] = useState(0);
  const [isLoading, setIsLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const loadedCountRef = useRef(0);
  const loadingRef = useRef(false);
  const seqRef = useRef(0);
  const virtuosoRef = useRef<VirtuosoHandle>(null);

  const config = useMemo<SearchConfig>(
    () =>
      searchConfig ?? {
        regex: false,
        caseSensitive: false,
        wholeWord: false,
        includeHidden: false,
      },
    [searchConfig],
  );

  const loadMore = useCallback(async () => {
    if (!fileId || !query || loadingRef.current) return;
    const offset = loadedCountRef.current;
    if (offset >= matchCount) return;

    loadingRef.current = true;
    setIsLoading(true);
    setError(null);
    const seq = seqRef.current;

    try {
      const page = await getSearchResultsPage(fileId, offset, PAGE_SIZE);
      if (seq !== seqRef.current) return;
      if (page.length === 0) {
        setError('加载搜索结果失败');
        return;
      }

      const rows: ResultRow[] = page.map((row) => ({
        rank: row.rank,
        line: row.content,
        visualIndex: row.visualIndex,
        hidden: row.hidden,
      }));

      setResults((prev) => {
        const next = [...prev];
        rows.forEach((row) => {
          next[row.rank] = row;
        });
        return next;
      });
      loadedCountRef.current = offset + page.length;
      setLoadedCount(loadedCountRef.current);
    } catch (e) {
      if (seq === seqRef.current) {
        logger.error('SearchResults', 'load error:', e);
        setError('加载搜索结果失败');
      }
    } finally {
      if (seq === seqRef.current) {
        loadingRef.current = false;
        setIsLoading(false);
      }
    }
  }, [fileId, query, matchCount]);

  const searchConfigKey = `${!!config.regex}${!!config.caseSensitive}${!!config.wholeWord}${config.mode ?? 'highlight'}${!!config.includeHidden}`;

  const resetPagination = useCallback(() => {
    seqRef.current += 1;
    loadedCountRef.current = 0;
    loadingRef.current = false;
    setResults([]);
    setLoadedCount(0);
    setIsLoading(false);
    setError(null);
  }, []);

  // 查询/文件/搜索配置/管线结果/折叠布局变化：清空旧页并只加载第一页；后续页由 Virtuoso endReached 触发
  useEffect(() => {
    resetPagination();
  }, [fileId, query, searchConfigKey, pipelineRevision, layoutRevision, resetPagination]);

  // 匹配总数收缩（例如过滤/搜索配置变化）：已加载 rank 可能越界或内容过期，重置重载
  useEffect(() => {
    if (matchCount < loadedCountRef.current) {
      resetPagination();
    }
  }, [matchCount, resetPagination]);

  useEffect(() => {
    if (!fileId || !query || matchCount === 0) return;
    // 仅在尚未加载任何页时自动加载第一页；matchCount 增大保留已加载页，
    // 后续页由 Virtuoso endReached 触发，避免总数变化导致自动预取下一页。
    if (loadedCountRef.current === 0) {
      void loadMore();
    }
  }, [fileId, query, matchCount, searchConfigKey, pipelineRevision, layoutRevision, loadMore]);

  // 当前匹配变化时滚动到可见位置（只滚动已加载的 rank）
  useEffect(() => {
    if (currentRank < 0 || currentRank >= loadedCount) return;
    virtuosoRef.current?.scrollToIndex({ index: currentRank, behavior: 'auto', align: 'center' });
  }, [currentRank, loadedCount]);

  if (!query) {
    return (
      <div className="px-3 py-6 text-center text-[11px] text-theme-muted select-none">
        输入搜索词查看结果列表
      </div>
    );
  }

  const footer = error ? (
    <div className="flex items-center justify-center gap-2 px-3 py-2 text-[11px] text-theme-danger border-t border-theme-subtle">
      <span>{error}</span>
      <button
        type="button"
        onClick={() => void loadMore()}
        className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded border border-theme-default text-theme-secondary hover:bg-theme-hover"
      >
        <RotateCw size={10} /> 重试
      </button>
    </div>
  ) : isLoading && results.length > 0 ? (
    <div className="px-3 py-2 text-center text-[11px] text-theme-muted border-t border-theme-subtle">
      加载更多…
    </div>
  ) : loadedCount >= matchCount && matchCount > 0 ? (
    <div className="px-3 py-2 text-center text-[11px] text-theme-muted border-t border-theme-subtle">
      已加载全部 {matchCount.toLocaleString()} 条
    </div>
  ) : null;

  return (
    <div className="flex-1 flex flex-col min-h-0 border-t border-theme-subtle">
      <div className="px-3 py-1.5 text-[11px] uppercase tracking-wider font-bold text-theme-muted select-none flex items-center justify-between">
        <span>结果</span>{' '}
        <span>
          {matchCount > 0
            ? `${loadedCount.toLocaleString()} / ${matchCount.toLocaleString()}`
            : '无匹配'}
        </span>
      </div>

      {matchCount === 0 ? (
        <div className="px-3 py-6 text-center text-[11px] text-theme-danger select-none">
          无结果
        </div>
      ) : results.length === 0 && isLoading ? (
        <SkeletonRows count={8} />
      ) : results.length === 0 && error ? (
        <div className="px-3 py-6 text-center text-[11px] text-theme-danger select-none">
          {error}
        </div>
      ) : (
        <div className="flex-1 min-h-0">
          <Virtuoso
            ref={virtuosoRef}
            data={results}
            endReached={() => void loadMore()}
            increaseViewportBy={200}
            style={{ height: '100%' }}
            itemContent={(_index, row) => (
              <button
                key={row.rank}
                onClick={() => onJumpToRank(row.rank)}
                className={`w-full text-left px-3 py-1 border-b border-theme-subtle transition-colors cursor-pointer hover:bg-theme-hover ${
                  row.hidden ? 'opacity-75' : ''
                } ${row.rank === currentRank ? 'bg-theme-accent/10' : ''}`}
                title={
                  row.hidden
                    ? `该匹配被当前过滤层隐藏，点击将展开所在隐藏段并跳转\n${row.line}`
                    : `跳转到第 ${row.rank + 1} 个匹配\n${row.line}`
                }
              >
                <div className="flex items-center gap-2 min-w-0">
                  <span className="text-[11px] text-theme-muted font-mono shrink-0">
                    {row.rank + 1}
                  </span>
                  <span className="text-[11px] text-theme-secondary truncate font-mono">
                    <ResultLine line={row.line || ' '} query={query} config={config} />
                  </span>
                  {row.hidden && (
                    <span className="text-[11px] text-theme-muted shrink-0">已隐藏</span>
                  )}
                </div>
              </button>
            )}
          />
        </div>
      )}
      {footer}
    </div>
  );
};
