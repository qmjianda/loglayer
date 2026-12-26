import { describe, expect, it } from 'vitest';
import {
  MAX_SCROLL_HEIGHT,
  computeRenderWindow,
  computeRulerGeometry,
  computeScrollGeometry,
  rulerPointerYToScrollTop,
} from './viewerGeometry';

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

describe('computeRulerGeometry / rulerPointerYToScrollTop 标尺几何', () => {
  it('空文件与零视口返回零几何', () => {
    expect(computeRulerGeometry(0, 0, 0, 0)).toEqual({ thumbHeight: 0, thumbTop: 0 });
    expect(computeRulerGeometry(100, 0, 500, 0)).toEqual({ thumbHeight: 0, thumbTop: 0 });
    expect(rulerPointerYToScrollTop(100, 0, 5, 1000)).toBe(0);
    expect(rulerPointerYToScrollTop(100, 500, 5, 0)).toBe(0);
  });

  it('普通文件指示条按物理滚动比例移动', () => {
    const geo = computeRulerGeometry(800, 1600, 500, 2000);

    expect(geo.thumbHeight).toBe(125);
    expect(geo.thumbTop).toBeCloseTo(187.5, 6);
  });

  it('超大缩放文件指示条到达底部且不低于最小高度', () => {
    const maxPhysical = MAX_SCROLL_HEIGHT + 100 - 800;
    const realTotal = 3_000_000 * 20;
    expect(computeRulerGeometry(0, maxPhysical, 800, realTotal).thumbTop).toBe(0);

    const bottom = computeRulerGeometry(maxPhysical, maxPhysical, 800, realTotal);
    expect(bottom.thumbHeight).toBe(5);
    expect(bottom.thumbTop).toBe(795);
  });

  it('越界 scrollTop 被夹取', () => {
    const geo = computeRulerGeometry(99999, 1600, 500, 2000);
    expect(geo.thumbTop).toBe(500 - geo.thumbHeight);
    expect(computeRulerGeometry(-50, 1600, 500, 2000).thumbTop).toBe(0);
  });

  it('指针位置映射全量滚动范围且中心跟随', () => {
    expect(rulerPointerYToScrollTop(0, 500, 125, 1600)).toBe(0);
    expect(rulerPointerYToScrollTop(250, 500, 125, 1600)).toBeCloseTo(800, 6);
    expect(rulerPointerYToScrollTop(500, 500, 125, 1600)).toBeCloseTo(1600, 6);

    const maxPhysical = MAX_SCROLL_HEIGHT + 100 - 800;
    expect(rulerPointerYToScrollTop(0, 800, 5, maxPhysical)).toBe(0);
    expect(rulerPointerYToScrollTop(800, 800, 5, maxPhysical)).toBe(maxPhysical);
  });
});
