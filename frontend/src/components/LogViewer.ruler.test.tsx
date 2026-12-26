import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, cleanup, fireEvent, render } from '@testing-library/react';
import { LOG_VIEWER } from '../constants';
import { computeScrollGeometry, rulerPointerYToScrollTop } from '../utils/viewerGeometry';
import { LogViewer } from './LogViewer';

vi.mock('../bridge_client', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../bridge_client')>();
  return { ...actual, readProcessedLines: vi.fn(async () => []) };
});

beforeEach(() => {
  vi.spyOn(HTMLElement.prototype, 'offsetWidth', 'get').mockReturnValue(500);
  vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(490);
  vi.spyOn(HTMLElement.prototype, 'clientHeight', 'get').mockReturnValue(400);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const baseProps = {
  fileId: 'ruler-file',
  searchQuery: '',
  searchConfig: { regex: false, caseSensitive: false, wholeWord: false },
  onAddLayer: vi.fn(),
};

describe('LogViewer Overview Ruler 与原生滚动条共存', () => {
  it('ruler 让出 10px 原生滚动条且保持可交互', async () => {
    render(<LogViewer totalLines={1000} {...baseProps} />);
    await act(async () => {
      window.dispatchEvent(new Event('resize'));
    });

    const ruler = document.querySelector('[data-logviewer-ruler]') as HTMLElement | null;
    expect(ruler).toBeTruthy();
    expect(ruler!.style.right).toBe('10px');
    expect(ruler!.style.pointerEvents).not.toBe('none');
  });

  it('拖动 ruler 覆盖 30M 缩放文件的全量滚动范围', async () => {
    const totalLines = 2_000_000;
    render(<LogViewer totalLines={totalLines} {...baseProps} />);
    await act(async () => {
      window.dispatchEvent(new Event('resize'));
    });

    const ruler = document.querySelector('[data-logviewer-ruler]') as HTMLElement;
    const container = document.querySelector('[data-logviewer]') as HTMLElement;
    expect(ruler).toBeTruthy();
    expect(container).toBeTruthy();

    const geometry = computeScrollGeometry(
      totalLines,
      LOG_VIEWER.LINE_HEIGHT,
      400,
      0,
      LOG_VIEWER.SCROLL_MARGIN,
    );
    expect(geometry.useScaling).toBe(true);

    let scrollTop = 0;
    Object.defineProperty(container, 'scrollTop', {
      configurable: true,
      get: () => scrollTop,
      set: (value: number) => {
        scrollTop = value;
      },
    });
    vi.spyOn(ruler, 'getBoundingClientRect').mockReturnValue({
      top: 20,
      left: 0,
      right: 12,
      bottom: 420,
      width: 12,
      height: 400,
      x: 0,
      y: 20,
      toJSON: () => ({}),
    } as DOMRect);

    const thumbHeight = 5;
    fireEvent.pointerDown(ruler, { button: 0, pointerId: 1, clientY: 20 + 200 });
    expect(scrollTop).toBeCloseTo(
      rulerPointerYToScrollTop(200, 400, thumbHeight, geometry.maxPhysicalScroll),
      3,
    );

    fireEvent.pointerMove(ruler, { pointerId: 1, clientY: 20 + 400 });
    expect(scrollTop).toBeCloseTo(geometry.maxPhysicalScroll, 3);

    fireEvent.pointerMove(ruler, { pointerId: 1, clientY: 20 });
    expect(scrollTop).toBeCloseTo(0, 3);
    fireEvent.pointerUp(ruler, { pointerId: 1, clientY: 20 });
  });

  it('ruler 上滚轮按逻辑行距滚动且大文件反算物理位移', async () => {
    const totalLines = 2_000_000;
    render(<LogViewer totalLines={totalLines} {...baseProps} />);
    await act(async () => {
      window.dispatchEvent(new Event('resize'));
    });

    const ruler = document.querySelector('[data-logviewer-ruler]') as HTMLElement;
    const container = document.querySelector('[data-logviewer]') as HTMLElement;
    const geometry = computeScrollGeometry(
      totalLines,
      LOG_VIEWER.LINE_HEIGHT,
      400,
      0,
      LOG_VIEWER.SCROLL_MARGIN,
    );
    let scrollTop = 0;
    Object.defineProperty(container, 'scrollTop', {
      configurable: true,
      get: () => scrollTop,
      set: (value: number) => {
        scrollTop = value;
      },
    });

    fireEvent.wheel(ruler, { deltaY: 100, deltaMode: 0 });
    expect(scrollTop).toBeCloseTo(
      (100 * geometry.maxPhysicalScroll) / geometry.maxLogicalScroll,
      3,
    );
  });
});
