/**
 * LogRow 空白显示与高亮段对齐验收测试。
 *
 * 追溯 spec: log-row-whitespace-highlight-alignment
 * - showWhitespace 将 tab 展开为两个显示字符时，搜索/图层高亮区间必须映射到显示文本，
 *   不得沿用原始内容的 UTF-16 偏移导致高亮错位或截断。
 */
import { describe, it, expect } from 'vitest';
import { render } from '@testing-library/react';
import { LogRow } from './LogRow';
import { LOG_VIEWER_COLORS } from '../../theme';
import type { LogLine, SearchConfig } from '../../types';

const baseProps = {
  index: 0,
  colors: LOG_VIEWER_COLORS.DARK,
  lineHeight: 20,
  gutterWidth: 48,
  showLineNumbers: true,
  fontSize: 13,
  isHighlighted: false,
  wordWrap: false,
  fontFamily: 'monospace',
  rawLineCount: 1,
  totalLines: 1,
};

const searchConfig: SearchConfig = {
  query: 'ERROR',
  regex: false,
  caseSensitive: true,
  wholeWord: false,
  mode: 'highlight',
};

describe('LogRow 空白展开与高亮对齐', () => {
  it('showWhitespace 展开 tab 后搜索高亮仍精确覆盖匹配文本', () => {
    const { container } = render(
      <LogRow
        {...baseProps}
        line={'a\tb ERROR'}
        showWhitespace
        searchQuery="ERROR"
        searchConfig={searchConfig}
      />,
    );
    const mark = container.querySelector('mark');
    expect(mark).not.toBeNull();
    expect(mark?.textContent).toBe('ERROR');
    const content = container.querySelector('.log-row-content');
    expect(content?.textContent).toBe('a→ b·ERROR');
    expect(content?.firstChild?.textContent).toBe('a→ b·');
  });

  it('showWhitespace 展开多个 tab 后引擎渲染段仍精确覆盖目标文本', () => {
    const line: LogLine = {
      index: 0,
      content: '\tX\tbold',
      segments: [{ start: 3, end: 7, styleToken: 'highlight|#ff0000|100|0' }],
    };
    const { container } = render(<LogRow {...baseProps} line={line} showWhitespace />);
    const content = container.querySelector('.log-row-content');
    expect(content?.textContent).toBe('→ X→ bold');
    const styled = Array.from(content?.querySelectorAll('span') ?? []).find(
      (el) => el.textContent === 'bold',
    );
    expect(styled).toBeTruthy();
  });
});

describe('LogRow 重叠高亮段合并', () => {
  it('搜索高亮与图层高亮重叠时字符只渲染一次且搜索优先', () => {
    const line: LogLine = {
      index: 0,
      content: 'ERROR failure',
      segments: [{ start: 0, end: 5, styleToken: 'highlight|#ef4444|100|0' }],
    };
    const { container } = render(
      <LogRow {...baseProps} line={line} searchQuery="ERR" searchConfig={searchConfig} />,
    );
    const content = container.querySelector('.log-row-content');
    expect(content?.textContent).toBe('ERROR failure');
    const mark = content?.querySelector('mark');
    expect(mark?.textContent).toBe('ERR');
    const remainder = Array.from(content?.querySelectorAll('span') ?? []).find(
      (el) => el.textContent === 'OR',
    );
    expect(remainder).toBeTruthy();
  });

  it('搜索高亮位于更长图层段内时仍可见且两侧图层样式保留', () => {
    const line: LogLine = {
      index: 0,
      content: 'ERROR',
      segments: [{ start: 0, end: 5, styleToken: 'highlight|#ef4444|100|0' }],
    };
    const { container } = render(
      <LogRow {...baseProps} line={line} searchQuery="RR" searchConfig={searchConfig} />,
    );
    const content = container.querySelector('.log-row-content');
    expect(content?.textContent).toBe('ERROR');
    expect(content?.querySelector('mark')?.textContent).toBe('RR');
    const spans = Array.from(content?.querySelectorAll('span') ?? []);
    expect(spans.map((el) => el.textContent)).toEqual(['E', 'OR']);
  });

  it('部分重叠的图层段按后段优先切分且不重复文本', () => {
    const line: LogLine = {
      index: 0,
      content: 'abcdef',
      segments: [
        { start: 0, end: 4, styleToken: 'highlight|#ef4444|100|0' },
        { start: 2, end: 6, styleToken: 'highlight|#3b82f6|100|0' },
      ],
    };
    const { container } = render(<LogRow {...baseProps} line={line} />);
    const content = container.querySelector('.log-row-content');
    expect(content?.textContent).toBe('abcdef');
    const spans = Array.from(content?.querySelectorAll('span') ?? []);
    expect(spans.map((el) => el.textContent)).toEqual(['ab', 'cdef']);
  });

  it('同区间重叠高亮保留后段的颜色', () => {
    const line: LogLine = {
      index: 0,
      content: 'ERROR',
      segments: [
        { start: 0, end: 5, styleToken: 'highlight|#ef4444|100|0' },
        { start: 0, end: 5, styleToken: 'highlight|#3b82f6|100|0' },
      ],
    };
    const { container } = render(<LogRow {...baseProps} line={line} />);
    const content = container.querySelector('.log-row-content');
    expect(content?.textContent).toBe('ERROR');
    const spans = Array.from(content?.querySelectorAll('span') ?? []);
    expect(spans).toHaveLength(1);
    expect(spans[0].textContent).toBe('ERROR');
    expect(spans[0].style.color).toBe('rgb(59, 130, 246)');
  });
});
