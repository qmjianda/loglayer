/**
 * LogRow 空白显示与高亮段对齐验收测试。
 *
 * 追溯 spec: log-row-whitespace-highlight-alignment
 * - showWhitespace 将 tab 展开为两个显示字符时，搜索/图层高亮区间必须映射到显示文本，
 *   不得沿用原始内容的 UTF-16 偏移导致高亮错位或截断。
 */
import { describe, it, expect, vi, afterEach } from 'vitest';
import { cleanup, fireEvent, render } from '@testing-library/react';
import { LogRow } from './LogRow';
import { LOG_VIEWER_COLORS } from '../../theme';
import type { LogLine, SearchConfig } from '../../types';

afterEach(cleanup);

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

describe('LogRow 搜索高亮宽松正则', () => {
  it('搜索使用后端宽松正则时仍渲染高亮片段', () => {
    const { container } = render(
      <LogRow
        {...baseProps}
        line={'error at ERROR'}
        searchQuery="(?i)ERROR"
        searchConfig={{ ...searchConfig, regex: true, caseSensitive: true }}
      />,
    );
    const marks = Array.from(container.querySelectorAll('mark')).map((el) => el.textContent);
    expect(marks).toEqual(['error', 'ERROR']);
  });

  it('搜索使用命名捕获组时仍渲染高亮片段', () => {
    const { container } = render(
      <LogRow
        {...baseProps}
        line={'xx ERROR yy'}
        searchQuery="(?P<word>ERROR)"
        searchConfig={{ ...searchConfig, regex: true }}
      />,
    );
    const marks = Array.from(container.querySelectorAll('mark')).map((el) => el.textContent);
    expect(marks).toEqual(['ERROR']);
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

describe('LogRow 折叠控制与上下文行', () => {
  const foldLine: LogLine = { index: 12, content: 'ERROR keep line' };
  const foldControl = { runStart: 13, runLen: 8, expanded: false };

  it('折叠锚点渲染 gutter 折叠按钮与行末 ⋯ 徽标，且不含可见计数文案', () => {
    const onToggleFold = vi.fn();
    const { container } = render(
      <LogRow
        {...baseProps}
        index={1}
        rawLineCount={100}
        totalLines={20}
        line={foldLine}
        visualIndex={1}
        foldControl={foldControl}
        onToggleFold={onToggleFold}
      />,
    );
    const buttons = container.querySelectorAll('button[data-fold-action]');
    expect(buttons).toHaveLength(2);
    const gutterButton = container.querySelector('.log-row-gutter button[data-fold-action]')!;
    expect(gutterButton.getAttribute('aria-expanded')).toBe('false');
    expect(gutterButton.getAttribute('aria-label')).toContain('8');
    expect(gutterButton.className).toContain('log-fold-button');
    const badge = container.querySelector('button.log-fold-badge')!;
    expect(badge.textContent).toBe('⋯');
    expect(badge.getAttribute('aria-label')).toContain('8');
    expect(badge.getAttribute('title')).toContain('14'); // 13 0-based -> 物理行 14
    const rowText = container.querySelector('.log-row')?.textContent ?? '';
    expect(rowText).not.toMatch(/行被过滤/);
    expect(rowText).not.toContain('点击展开');
    expect(rowText).not.toContain('物理行');

    fireEvent.click(gutterButton);
    expect(onToggleFold).toHaveBeenLastCalledWith(13, true);
    fireEvent.click(badge);
    expect(onToggleFold).toHaveBeenCalledTimes(2);
    expect(onToggleFold).toHaveBeenLastCalledWith(13, true);
  });

  it('展开态显示 ▾ 且不渲染行末 ⋯ 徽标，再次点击折叠', () => {
    const onToggleFold = vi.fn();
    const { container } = render(
      <LogRow
        {...baseProps}
        index={1}
        rawLineCount={100}
        totalLines={20}
        line={foldLine}
        visualIndex={1}
        foldControl={{ runStart: 13, runLen: 8, expanded: true }}
        onToggleFold={onToggleFold}
      />,
    );
    expect(container.querySelector('button.log-fold-badge')).toBeNull();
    const button = container.querySelector('.log-row-gutter button[data-fold-action]')!;
    expect(button.getAttribute('aria-expanded')).toBe('true');
    expect(button.getAttribute('aria-label')).toContain('折叠');
    fireEvent.click(button);
    expect(onToggleFold).toHaveBeenCalledWith(13, false);
  });

  it('虚拟行号使用稳定 visualIndex，上下文行留空并应用淡化 Token', () => {
    const { container, rerender } = render(
      <LogRow
        {...baseProps}
        index={5}
        rawLineCount={100}
        totalLines={20}
        line={{ index: 40, content: 'visible line' }}
        visualIndex={3}
      />,
    );
    expect(container.querySelector('.gutter-virtual')?.textContent).toBe('4');

    rerender(
      <LogRow
        {...baseProps}
        index={5}
        rawLineCount={100}
        totalLines={20}
        line={{ index: 40, content: 'hidden context' }}
        visualIndex={null}
        hiddenContext
      />,
    );
    expect(container.querySelector('.gutter-virtual')?.textContent).toBe('');
    const row = container.querySelector('.log-row') as HTMLElement;
    expect(row.getAttribute('data-log-context')).toBe('true');
    expect(row.style.backgroundColor).toBeTruthy();
    const content = container.querySelector('.log-row-content') as HTMLElement;
    expect(content.style.color).toBeTruthy();
  });
});
