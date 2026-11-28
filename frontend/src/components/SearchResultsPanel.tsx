/**
 * SearchResultsPanel - 搜索结果列表
 *
 * 按 rank 区间分批拉取匹配物理行号 + 行内容预览，使用 Virtuoso 虚拟化，
 * 滚动到底部时按需加载下一页。
 */
import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Virtuoso, VirtuosoHandle } from 'react-virtuoso';
import { RotateCw } from 'lucide-react';
import { getSearchMatchesRange, readProcessedLines, physicalToVisualIndex } from '../bridge_client';
import { renderWithIsolation } from '../rendering/registry';
import { SkeletonRows } from './common/SkeletonRows';
import type { SearchConfig } from '../types';

interface SearchResultsPanelProps {
  fileId: string | null;
  query: string;
  matchCount: number;
  currentRank: number;
  searchConfig?: SearchConfig;
  onJumpToLine: (visualIndex: number) => void;
}

interface ResultRow {
  rank: number;
  line: string;
}

const PAGE_SIZE = 50;

const ResultLine: React.FC<{ line: string; query: string; config: SearchConfig }> = ({
  line,
  query,
  config,
}) => {
  const segments = useMemo(() => {
    if (!query) return [];
    return renderWithIsolation('HIGHLIGHT', line, {
      query,
      regex: config.regex,
      caseSensitive: config.caseSensitive,
      wholeWord: config.wholeWord ?? false,
      color: '#fbbf24',
      opacity: 100,
      isSearch: true,
    }).segments;
  }, [line, query, config]);

  if (segments.length === 0) return <>{line}</>;
  const parts: React.ReactNode[] = [];
  let cursor = 0;
  [...segments]
    .sort((a, b) => a.start - b.start)
    .forEach((segment, index) => {
      if (segment.start > cursor) {
        parts.push(line.slice(cursor, segment.start));
      }
      parts.push(
        <span
          key={`${segment.start}-${index}`}
          style={{ backgroundColor: segment.color, opacity: segment.opacity / 100 }}
          className="rounded-sm text-slate-900 font-medium"
        >
          {line.slice(segment.start, segment.end)}
        </span>,
      );
      cursor = Math.max(cursor, segment.end);
    });
  if (cursor < line.length) parts.push(line.slice(cursor));
  return <>{parts}</>;
};

export const SearchResultsPanel: React.FC<SearchResultsPanelProps> = ({
  fileId,
  query,
  matchCount,
  currentRank,
  searchConfig,
  onJumpToLine,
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
      const physicalLines = await getSearchMatchesRange(fileId, offset, PAGE_SIZE);
      if (seq !== seqRef.current) return;
      if (physicalLines.length === 0) {
        loadedCountRef.current = matchCount;
        setLoadedCount(matchCount);
        return;
      }

      const visualIndexes = await Promise.all(
        physicalLines.map((physical) => physicalToVisualIndex(fileId, physical)),
      );
      if (seq !== seqRef.current) return;

      const minV = Math.min(...visualIndexes);
      const maxV = Math.max(...visualIndexes);
      const lines = await readProcessedLines(fileId, minV, maxV - minV + 1);
      if (seq !== seqRef.current) return;

      const rows: ResultRow[] = visualIndexes.map((v, i) => {
        const raw = lines[v - minV];
        const content =
          raw && typeof raw !== 'string'
            ? ((raw as { content?: string }).content ?? '')
            : ((raw as string | undefined) ?? '');
        return { rank: offset + i, line: content };
      });

      setResults((prev) => {
        const next = [...prev];
        rows.forEach((row) => {
          next[row.rank] = row;
        });
        return next;
      });
      loadedCountRef.current = offset + physicalLines.length;
      setLoadedCount(loadedCountRef.current);
    } catch (e) {
      if (seq === seqRef.current) {
        console.error('[SearchResults] load error:', e);
        setError('加载搜索结果失败');
      }
    } finally {
      if (seq === seqRef.current) {
        loadingRef.current = false;
        setIsLoading(false);
      }
    }
  }, [fileId, query, matchCount]);

  // 查询变化：清空并只加载第一页；后续页由 Virtuoso endReached 触发
  useEffect(() => {
    seqRef.current += 1;
    loadedCountRef.current = 0;
    loadingRef.current = false;
    setResults([]);
    setLoadedCount(0);
    setIsLoading(false);
    setError(null);
  }, [fileId, query]);

  useEffect(() => {
    if (!fileId || !query || matchCount === 0) return;
    void loadMore();
  }, [fileId, query, matchCount, loadMore]);

  // 当前匹配变化时滚动到可见位置（只滚动已加载的 rank）
  useEffect(() => {
    if (currentRank < 0 || currentRank >= loadedCount) return;
    virtuosoRef.current?.scrollToIndex({ index: currentRank, behavior: 'auto', align: 'center' });
  }, [currentRank, loadedCount]);

  if (!query) {
    return (
      <div className="px-3 py-6 text-center text-[10px] text-theme-muted select-none">
        输入搜索词查看结果列表
      </div>
    );
  }

  const footer = error ? (
    <div className="flex items-center justify-center gap-2 px-3 py-2 text-[10px] text-red-500 border-t border-theme-subtle">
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
    <div className="px-3 py-2 text-center text-[10px] text-theme-muted border-t border-theme-subtle">
      加载更多…
    </div>
  ) : loadedCount >= matchCount && matchCount > 0 ? (
    <div className="px-3 py-2 text-center text-[10px] text-theme-muted border-t border-theme-subtle">
      已加载全部 {matchCount.toLocaleString()} 条
    </div>
  ) : null;

  return (
    <div className="flex-1 flex flex-col min-h-0 border-t border-theme-subtle">
      <div className="px-3 py-1.5 text-[10px] uppercase tracking-wider font-bold text-theme-muted select-none flex items-center justify-between">
        <span>结果</span>{' '}
        <span>
          {matchCount > 0
            ? `${loadedCount.toLocaleString()} / ${matchCount.toLocaleString()}`
            : '无匹配'}
        </span>
      </div>

      {matchCount === 0 ? (
        <div className="px-3 py-6 text-center text-[10px] text-red-500 select-none">无结果</div>
      ) : results.length === 0 && isLoading ? (
        <SkeletonRows count={8} />
      ) : results.length === 0 && error ? (
        <div className="px-3 py-6 text-center text-[10px] text-red-500 select-none">{error}</div>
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
                onClick={() => onJumpToLine(row.rank)}
                className={`w-full text-left px-3 py-1 border-b border-theme-subtle hover:bg-theme-hover transition-colors cursor-pointer ${
                  row.rank === currentRank ? 'bg-blue-500/10' : ''
                }`}
                title={`跳转到第 ${row.rank + 1} 个匹配`}
              >
                <div className="flex items-center gap-2 min-w-0">
                  <span className="text-[9px] text-theme-muted font-mono shrink-0">
                    {row.rank + 1}
                  </span>
                  <span className="text-[10px] text-theme-secondary truncate font-mono">
                    <ResultLine line={row.line || ' '} query={query} config={config} />
                  </span>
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
