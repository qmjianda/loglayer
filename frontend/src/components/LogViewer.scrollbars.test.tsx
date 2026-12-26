import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, render, waitFor } from '@testing-library/react';
import { LogViewer } from './LogViewer';

vi.mock('../bridge_client', () => ({
  readProcessedLines: vi.fn().mockResolvedValue([]),
}));

const originalClientHeight = Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'clientHeight');
const originalClientWidth = Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'clientWidth');

function mockViewportHeight() {
  Object.defineProperty(HTMLElement.prototype, 'clientHeight', {
    configurable: true,
    get: () => 600,
  });
  Object.defineProperty(HTMLElement.prototype, 'clientWidth', {
    configurable: true,
    get: () => 900,
  });
}

afterEach(() => {
  cleanup();
  if (originalClientHeight) {
    Object.defineProperty(HTMLElement.prototype, 'clientHeight', originalClientHeight);
  }
  if (originalClientWidth) {
    Object.defineProperty(HTMLElement.prototype, 'clientWidth', originalClientWidth);
  }
  vi.clearAllMocks();
});

const baseProps = {
  totalLines: 100,
  fileId: 'f-layout',
  searchQuery: '',
  searchConfig: { regex: false, caseSensitive: false, wholeWord: false },
  onAddLayer: vi.fn(),
};

describe('LogViewer 右侧滚动条与 Overview Ruler 布局', () => {
  it('默认无图层/书签标记时不渲染空 Ruler，只显示自绘滚动条', async () => {
    mockViewportHeight();
    render(<LogViewer {...baseProps} />);

    await waitFor(() => {
      expect(document.querySelector('[data-log-scrollbar="vertical"]')).toBeTruthy();
    });
    expect(document.querySelector('[data-log-ruler]')).toBeNull();
  });

  it('有书签标记时 Ruler 显示在滚动条左侧，且不再绘制第二个滚动位置指示框', async () => {
    mockViewportHeight();
    render(<LogViewer {...baseProps} bookmarks={{ 0: '' }} />);

    await waitFor(() => {
      expect(document.querySelector('[data-log-ruler]')).toBeTruthy();
      expect(document.querySelector('[data-log-scrollbar="vertical"]')).toBeTruthy();
    });
    const ruler = document.querySelector('[data-log-ruler]') as HTMLElement;
    const scrollbar = document.querySelector('[data-log-scrollbar="vertical"]') as HTMLElement;
    expect(ruler.nextElementSibling).toBe(scrollbar);
    // 只保留书签标记（1 个），不再有 Ruler 自带的滚动位置指示框
    expect(ruler.children.length).toBe(1);
    expect(ruler.innerHTML).not.toContain('rgba(255, 255, 255');
  });

  it('有图层分布标记时显示 Ruler', async () => {
    mockViewportHeight();
    render(
      <LogViewer {...baseProps} layerStats={{ search: { count: 10, distribution: [0, 3, 7] } }} />,
    );

    await waitFor(() => {
      const ruler = document.querySelector('[data-log-ruler]') as HTMLElement;
      expect(ruler).toBeTruthy();
      expect(ruler.children.length).toBe(2);
    });
  });
});
