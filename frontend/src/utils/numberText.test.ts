import { describe, expect, it } from 'vitest';
import { parseFiniteNumberText } from './numberText';

describe('parseFiniteNumberText', () => {
  it('接受有限十进制数值并裁剪空白', () => {
    expect(parseFiniteNumberText(' 12.5 ')).toBe(12.5);
    expect(parseFiniteNumberText('-1e2')).toBe(-100);
    expect(parseFiniteNumberText('+0.5')).toBe(0.5);
    expect(parseFiniteNumberText('.5')).toBe(0.5);
  });

  it('拒绝非数值、NaN/Infinity 文本与溢出到无穷大的科学计数法', () => {
    for (const raw of ['', 'abc', 'NaN', 'Infinity', 'inf', '1e999', '-1e999', '+1E999', '1e309']) {
      expect(parseFiniteNumberText(raw)).toBeNull();
    }
  });
});
