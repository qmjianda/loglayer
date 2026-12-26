import { describe, expect, it } from 'vitest';
import {
  BOTTOM_BLANK_RATIO,
  MAX_SCROLL_HEIGHT,
  computeRenderWindow,
  computeScrollGeometry,
} from './viewerGeometry';

describe('computeScrollGeometry 缩放几何与显式底部留白', () => {
  it('0 行文件不产生滚动范围与留白', () => {
    const geometry = computeScrollGeometry(0, 20, 500, 0);

    expect(geometry.realTotalHeight).toBe(0);
    expect(geometry.useScaling).toBe(false);
    expect(geometry.bottomBlank).toBe(0);
    expect(geometry.virtualTotalHeight).toBe(500);
    expect(geometry.maxPhysicalScroll).toBe(0);
    expect(geometry.maxLogicalScroll).toBe(0);
    expect(geometry.logicalScrollTop).toBe(0);
  });

  it('短文件（内容不超过视口）不追加底部留白', () => {
    const geometry = computeScrollGeometry(10, 20, 500, 0);

    expect(geometry.realTotalHeight).toBe(200);
    expect(geometry.bottomBlank).toBe(0);
    expect(geometry.maxPhysicalScroll).toBe(0);
    expect(geometry.maxLogicalScroll).toBe(0);
  });

  it('普通可滚动文件追加半屏底部留白，物理/逻辑范围一致', () => {
    const viewportHeight = 500;
    const geometry = computeScrollGeometry(100, 20, viewportHeight, 300);
    const expectedBlank = Math.round(viewportHeight * BOTTOM_BLANK_RATIO);

    expect(geometry.realTotalHeight).toBe(2000);
    expect(geometry.useScaling).toBe(false);
    expect(geometry.bottomBlank).toBe(expectedBlank);
    expect(geometry.virtualTotalHeight).toBe(2000 + expectedBlank);
    expect(geometry.maxPhysicalScroll).toBe(2000 + expectedBlank - viewportHeight);
    expect(geometry.maxLogicalScroll).toBe(2000 + expectedBlank - viewportHeight);
    expect(geometry.logicalScrollTop).toBe(300);
  });

  it('超过 30M px 时按比例映射且物理范围包含缩放后的底部留白', () => {
    const totalLines = 3_000_000;
    const lineHeight = 20;
    const viewportHeight = 800;
    const scrollTop = 15_000_000;
    const geometry = computeScrollGeometry(totalLines, lineHeight, viewportHeight, scrollTop);
    const realTotalHeight = 60_000_000;
    const expectedBlank = Math.round(viewportHeight * BOTTOM_BLANK_RATIO);
    const expectedPhysicalBlank = (expectedBlank * MAX_SCROLL_HEIGHT) / realTotalHeight;
    const expectedVirtualHeight = Math.ceil(MAX_SCROLL_HEIGHT + expectedPhysicalBlank);

    expect(MAX_SCROLL_HEIGHT).toBe(30_000_000);
    expect(geometry.realTotalHeight).toBe(realTotalHeight);
    expect(geometry.useScaling).toBe(true);
    expect(geometry.bottomBlank).toBe(expectedBlank);
    expect(geometry.virtualTotalHeight).toBe(expectedVirtualHeight);
    expect(geometry.maxPhysicalScroll).toBe(expectedVirtualHeight - viewportHeight);
    expect(geometry.maxLogicalScroll).toBe(realTotalHeight + expectedBlank - viewportHeight);
    expect(geometry.logicalScrollTop).toBeCloseTo(
      (scrollTop / geometry.maxPhysicalScroll) * geometry.maxLogicalScroll,
      6,
    );
  });

  it('22.9M 行滚到底时最后一行停在底部留白上方而非被裁切', () => {
    const totalLines = 22_919_353;
    const lineHeight = 20;
    const viewportHeight = 667;
    const realTotalHeight = totalLines * lineHeight;
    const geometry = computeScrollGeometry(totalLines, lineHeight, viewportHeight, 1e12);

    expect(geometry.useScaling).toBe(true);
    expect(geometry.scrollTop).toBe(geometry.maxPhysicalScroll);
    expect(geometry.logicalScrollTop).toBeCloseTo(geometry.maxLogicalScroll, 6);

    // 最后一行底边相对视口顶部的屏幕位置 = realTotalHeight - logicalScrollTop
    const lastRowBottom = realTotalHeight - geometry.logicalScrollTop;
    expect(lastRowBottom).toBeCloseTo(viewportHeight - geometry.bottomBlank, 6);
    expect(lastRowBottom).toBeGreaterThan(0);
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
