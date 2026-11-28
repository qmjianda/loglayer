import React, { useMemo } from 'react';
import { renderWithIsolation } from '../../rendering/registry';
import type { SearchConfig } from '../../types';

interface HighlightedTextProps {
  content: string;
  query: string;
  config: Pick<SearchConfig, 'regex' | 'caseSensitive' | 'wholeWord'>;
}

/** 在文本中高亮搜索命中片段，保留未命中的完整内容。 */
export const HighlightedText: React.FC<HighlightedTextProps> = ({ content, query, config }) => {
  const segments = useMemo(() => {
    if (!query) return [];
    return renderWithIsolation('HIGHLIGHT', content, {
      query,
      regex: config.regex,
      caseSensitive: config.caseSensitive,
      wholeWord: config.wholeWord ?? false,
      color: '#fbbf24',
      opacity: 100,
      isSearch: true,
    }).segments;
  }, [content, query, config]);

  if (segments.length === 0) return <>{content}</>;

  const parts: React.ReactNode[] = [];
  let cursor = 0;
  [...segments]
    .sort((a, b) => a.start - b.start)
    .forEach((segment, index) => {
      if (segment.start > cursor) parts.push(content.slice(cursor, segment.start));
      parts.push(
        <span
          key={`${segment.start}-${index}`}
          style={{ backgroundColor: segment.color, opacity: segment.opacity / 100 }}
          className="rounded-sm text-slate-900 font-medium"
        >
          {content.slice(segment.start, segment.end)}
        </span>,
      );
      cursor = Math.max(cursor, segment.end);
    });
  if (cursor < content.length) parts.push(content.slice(cursor));
  return <>{parts}</>;
};
