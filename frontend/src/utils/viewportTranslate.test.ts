import { describe, it, expect } from 'vitest';
import { computeViewportTranslateY } from './viewportTranslate';

/**
 * 回归测试：内容窗口分为两层：
 * - 父层承担物理 scrollTop 平移并裁剪到视口高度；
 * - 内层行容器按逻辑窗口偏移：windowStart*lineHeight - logicalScrollTop。
 * 稳定后行屏幕位置 = windowStart*lineHeight - logicalScrollTop（连续，不按行跳动）。
 */
describe('computeViewportTranslateY（逻辑窗口偏移）', () => {
  const lineHeight = 20;

  it('非缩放（逻辑=物理滚动）：窗口基准平移为首行逻辑位置减滚动量', () => {
    expect(computeViewportTranslateY(50, lineHeight, 1000)).toBe(0);
    expect(computeViewportTranslateY(50, lineHeight, 1000 - 40)).toBe(40);
  });

  it('缩放模式：半行逻辑滚动产生连续 -10px 偏移而非 0', () => {
    expect(computeViewportTranslateY(0, lineHeight, 10)).toBe(-10);
    expect(computeViewportTranslateY(0, lineHeight, 20)).toBe(-20);
  });

  it('窗口 re-anchor 到 windowStart 后：逻辑滚到 windowStart 行首时偏移为 0', () => {
    const ws = 25;
    const logical = ws * lineHeight;
    expect(computeViewportTranslateY(ws, lineHeight, logical)).toBe(0);
  });
});
