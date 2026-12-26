import { describe, expect, it } from 'vitest';
import { MIN_SCROLLBAR_THUMB_SIZE, computeScrollbarThumb, scrollTopForThumbTop } from './scrollbar';

describe('computeScrollbarThumb（VS Code ScrollbarState 同款滑块几何）', () => {
  it('内容不超过视口时不需要滚动条', () => {
    const metrics = computeScrollbarThumb({
      trackSize: 600,
      visibleSize: 600,
      scrollSize: 600,
      scrollPosition: 0,
    });
    expect(metrics.needed).toBe(false);
    expect(metrics.thumbSize).toBe(0);
    expect(metrics.maxScroll).toBe(0);
  });

  it('22.9M 行虚拟高度下滑块保持最小 44px，而不是缩成 0.015px', () => {
    const metrics = computeScrollbarThumb({
      trackSize: 667,
      visibleSize: 667,
      scrollSize: 30_000_000,
      scrollPosition: 0,
    });

    expect(metrics.needed).toBe(true);
    expect(metrics.thumbSize).toBe(MIN_SCROLLBAR_THUMB_SIZE);
    expect(metrics.thumbSize).toBe(44);
    expect(metrics.trackTravel).toBe(667 - 44);
    expect(metrics.maxScroll).toBe(30_000_000 - 667);
    expect(metrics.scrollRatio).toBeCloseTo((667 - 44) / (30_000_000 - 667), 10);
    expect(metrics.thumbPosition).toBe(0);
  });

  it('滚动到末尾时滑块贴轨道底部且位置与比例一致', () => {
    const maxScroll = 30_000_000 - 667;
    const metrics = computeScrollbarThumb({
      trackSize: 667,
      visibleSize: 667,
      scrollSize: 30_000_000,
      scrollPosition: maxScroll,
    });

    expect(metrics.thumbPosition).toBe(metrics.trackTravel);
    expect(scrollTopForThumbTop(metrics.trackTravel, metrics)).toBe(maxScroll);
  });

  it('普通文件按比例计算滑块但不少于最小长度', () => {
    const metrics = computeScrollbarThumb({
      trackSize: 500,
      visibleSize: 500,
      scrollSize: 2000,
      scrollPosition: 750,
    });

    expect(metrics.needed).toBe(true);
    expect(metrics.thumbSize).toBe(125);
    expect(metrics.trackTravel).toBe(375);
    expect(metrics.scrollRatio).toBe(375 / 1500);
    expect(metrics.thumbPosition).toBe(Math.round(750 * (375 / 1500)));
  });

  it('轨道小于最小滑块高度时滑块不溢出轨道', () => {
    const metrics = computeScrollbarThumb({
      trackSize: 30,
      visibleSize: 30,
      scrollSize: 300,
      scrollPosition: 0,
    });
    expect(metrics.thumbSize).toBe(30);
    expect(metrics.trackTravel).toBe(0);
    expect(metrics.thumbPosition).toBe(0);
    expect(scrollTopForThumbTop(10, metrics)).toBe(0);
  });

  it('越界滚动位置被夹取', () => {
    const metrics = computeScrollbarThumb({
      trackSize: 500,
      visibleSize: 500,
      scrollSize: 2000,
      scrollPosition: 1e9,
    });
    expect(metrics.thumbPosition).toBe(metrics.trackTravel);
    expect(scrollTopForThumbTop(-100, metrics)).toBe(0);
    expect(scrollTopForThumbTop(1e9, metrics)).toBe(metrics.maxScroll);
  });
});
