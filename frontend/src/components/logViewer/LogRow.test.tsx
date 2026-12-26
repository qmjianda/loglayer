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
