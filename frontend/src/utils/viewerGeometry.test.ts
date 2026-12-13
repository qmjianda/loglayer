import { describe, expect, it } from 'vitest';
import { MAX_SCROLL_HEIGHT, computeRenderWindow, computeScrollGeometry } from './viewerGeometry';

describe('computeScrollGeometry 缩放几何', () => {
  it('0 行文件不产生滚动范围', () => {
    const geometry = computeScrollGeometry(0, 20, 500, 0, 100);

    expect(geometry.realTotalHeight).toBe(0);
    expect(geometry.useScaling).toBe(false);
    expect(geometry.maxPhysicalScroll).toBe(0);
    expect(geometry.maxLogicalScroll).toBe(0);
    expect(geometry.logicalScrollTop).toBe(0);
  });

  it('普通文件物理 scrollTop 等于逻辑 scrollTop', () => {
    const geometry = computeScrollGeometry(100, 20, 500, 300, 100);

    expect(geometry.realTotalHeight).toBe(2000);
    expect(geometry.useScaling).toBe(false);
    expect(geometry.maxPhysicalScroll).toBe(1600);
    expect(geometry.maxLogicalScroll).toBe(1500);
    expect(geometry.logicalScrollTop).toBe(300);
  });

  it('超过 30M px 时按比例映射逻辑 scrollTop', () => {
    const totalLines = 3_000_000;
    const lineHeight = 20;
    const viewportHeight = 800;
    const scrollTop = 15_000_000;
    const geometry = computeScrollGeometry(totalLines, lineHeight, viewportHeight, scrollTop, 100);

    expect(MAX_SCROLL_HEIGHT).toBe(30_000_000);
    expect(geometry.realTotalHeight).toBe(60_000_000);
    expect(geometry.useScaling).toBe(true);
    expect(geometry.maxPhysicalScroll).toBe(MAX_SCROLL_HEIGHT + 100 - viewportHeight);
    expect(geometry.maxLogicalScroll).toBe(60_000_000 - viewportHeight);
    expect(geometry.logicalScrollTop).toBeCloseTo(
      (scrollTop / geometry.maxPhysicalScroll) * geometry.maxLogicalScroll,
      6,
    );
  });
});

describe('computeRenderWindow 渲染窗口', () => {
  it('首屏至少保留 50 行缓冲', () => {
    const window = computeRenderWindow(100, 20, 0, 0);

    expect(window.topVisibleLine).toBe(0);
    expect(window.visibleRows).toBe(1);
    expect(window.windowBuffer).toBe(50);
    expect(window.windowSize).toBe(100);
    expect(window.maxWindowStart).toBe(0);
    expect(window.desiredWindowStart).toBe(0);
  });

  it('末行窗口夹取到 maxWindowStart', () => {
    const window = computeRenderWindow(1000, 20, 500, 999 * 20);

    expect(window.topVisibleLine).toBe(999);
    expect(window.visibleRows).toBe(25);
    expect(window.windowSize).toBe(125);
    expect(window.maxWindowStart).toBe(875);
    expect(window.desiredWindowStart).toBe(875);
  });

  it('超大文件窗口随逻辑行平移', () => {
    const window = computeRenderWindow(30_000_000, 20, 800, 10_000_000);

    expect(window.topVisibleLine).toBe(500_000);
    expect(window.visibleRows).toBe(40);
    expect(window.windowBuffer).toBe(50);
    expect(window.windowSize).toBe(140);
    expect(window.desiredWindowStart).toBe(499_950);
  });
});
