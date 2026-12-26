import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render } from '@testing-library/react';
import { VirtualScrollbar } from './VirtualScrollbar';

afterEach(cleanup);

describe('VirtualScrollbar 自绘纵向滚动条', () => {
  it('大文件滑块至少 44px 并带 scrollbar 语义', () => {
    const { container } = render(
      <VirtualScrollbar
        trackSize={667}
        scrollSize={30_000_000}
        scrollPosition={0}
        onScrollTo={vi.fn()}
      />,
    );

    const track = container.querySelector('[data-log-scrollbar="vertical"]') as HTMLElement;
    const thumb = container.querySelector('[data-log-scrollbar-thumb="true"]') as HTMLElement;
    expect(track).toBeTruthy();
    expect(track.getAttribute('role')).toBe('scrollbar');
    expect(track.getAttribute('aria-orientation')).toBe('vertical');
    expect(track.getAttribute('aria-valuemax')).toBe(String(30_000_000 - 667));
    expect(thumb.style.height).toBe('44px');
    expect(thumb.style.top).toBe('0px');
    expect(track.style.width).toBe('14px');
  });

  it('点击轨道空白处把滑块中心移到点击位置并换算 scrollTop', () => {
    const onScrollTo = vi.fn();
    const { container } = render(
      <VirtualScrollbar
        trackSize={500}
        scrollSize={2000}
        scrollPosition={0}
        onScrollTo={onScrollTo}
      />,
    );

    const track = container.querySelector('[data-log-scrollbar="vertical"]') as HTMLElement;
    track.getBoundingClientRect = () =>
      ({ top: 100, bottom: 600, left: 0, right: 14, width: 14, height: 500 }) as DOMRect;
    // 点击纵向中点：滑块中心应在 250px，thumbTop = 250 - 62.5 = 187.5
    fireEvent.pointerDown(track, { clientY: 350, pointerId: 1 });

    expect(onScrollTo).toHaveBeenCalledTimes(1);
    const metrics = computeExpected(500, 500, 2000);
    const expectedTop = 250 - metrics.thumbSize / 2;
    expect(onScrollTo.mock.calls[0][0]).toBeCloseTo(expectedTop / metrics.scrollRatio, 3);
  });

  it('拖动滑块按比例更新 scrollTop 并夹取边界', () => {
    const onScrollTo = vi.fn();
    const { container } = render(
      <VirtualScrollbar
        trackSize={500}
        scrollSize={2000}
        scrollPosition={0}
        onScrollTo={onScrollTo}
      />,
    );

    const thumb = container.querySelector('[data-log-scrollbar-thumb="true"]') as HTMLElement;
    const originalCapture = HTMLElement.prototype.setPointerCapture;
    const originalRelease = HTMLElement.prototype.releasePointerCapture;
    HTMLElement.prototype.setPointerCapture = vi.fn();
    HTMLElement.prototype.releasePointerCapture = vi.fn();
    try {
      fireEvent.pointerDown(thumb, { clientY: 100, pointerId: 1 });
      fireEvent.pointerMove(thumb, { clientY: 200, pointerId: 1 });
      expect(onScrollTo.mock.calls.length).toBeGreaterThanOrEqual(1);
      const metrics = computeExpected(500, 500, 2000);
      expect(onScrollTo.mock.calls[0][0]).toBeCloseTo(100 / metrics.scrollRatio, 3);

      fireEvent.pointerMove(thumb, { clientY: 100000, pointerId: 1 });
      expect(onScrollTo.mock.calls.at(-1)?.[0]).toBe(1500);
      fireEvent.pointerCancel(thumb, { pointerId: 1 });
    } finally {
      HTMLElement.prototype.setPointerCapture = originalCapture;
      HTMLElement.prototype.releasePointerCapture = originalRelease;
    }
  });
});

function computeExpected(trackSize: number, visibleSize: number, scrollSize: number) {
  const thumbSize = Math.max(44, Math.round((trackSize * visibleSize) / scrollSize));
  const trackTravel = trackSize - thumbSize;
  const maxScroll = scrollSize - visibleSize;
  return { thumbSize, trackTravel, maxScroll, scrollRatio: trackTravel / maxScroll };
}
