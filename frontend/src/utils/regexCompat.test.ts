import { describe, expect, it } from 'vitest';
import { isRustOnlyFlagSyntax, translateRustRegex } from './regexCompat';

describe('translateRustRegex 共享宽松正则转换契约', () => {
  it('起始全局内联标志合并到 JS flags（含取反与多个标志）', () => {
    expect(translateRustRegex('(?i)ERROR', 'g')).toEqual({ source: 'ERROR', flags: 'gi' });
    expect(translateRustRegex('(?-i)ERROR', 'gi')).toEqual({ source: 'ERROR', flags: 'g' });
    expect(translateRustRegex('(?mi)^ERROR$', '')).toEqual({
      source: '^ERROR$',
      flags: 'im',
    });
    expect(translateRustRegex('(?i)(?s).+', '')).toEqual({ source: '.+', flags: 'is' });
  });

  it('命名捕获组转换且跳过字符类/转义字面量', () => {
    expect(translateRustRegex('(?P<word>ERROR)', 'i')).toEqual({
      source: '(?<word>ERROR)',
      flags: 'i',
    });
    expect(translateRustRegex('\\[(?P<x>a)\\]', '')).toEqual({
      source: '\\[(?<x>a)\\]',
      flags: '',
    });
    expect(translateRustRegex('[(?i)]+', '')).toEqual({ source: '[(?i)]+', flags: '' });
  });

  it('无效果的内联/作用域标志退化移除，作用域改标志保守放弃', () => {
    expect(translateRustRegex('a(?i)b', 'i')).toEqual({ source: 'ab', flags: 'i' });
    expect(translateRustRegex('(?i:ERROR)', 'i')).toEqual({ source: '(?:ERROR)', flags: 'i' });
    expect(translateRustRegex('(?i:ERROR)', '')).toBeNull();
    expect(translateRustRegex('a(?i)b', '')).toBeNull();
  });

  it('不可表示的 Rust 标志或非法标志写法返回 null', () => {
    expect(translateRustRegex('(?x)a b', '')).toBeNull();
    expect(translateRustRegex('(?U)a+', '')).toBeNull();
    expect(translateRustRegex('(?ii)a', '')).toBeNull();
    expect(translateRustRegex('(?i-)a', '')).toBeNull();
    expect(translateRustRegex('(?-)a', '')).toBeNull();
  });

  it('isRustOnlyFlagSyntax 仅识别 JS 不可等价表示的标志语法', () => {
    expect(isRustOnlyFlagSyntax('(?x) a b')).toBe(true);
    expect(isRustOnlyFlagSyntax('(?-i:ERROR)')).toBe(true);
    expect(isRustOnlyFlagSyntax('(?i:ERROR)')).toBe(true);
    expect(isRustOnlyFlagSyntax('(?i)ERROR')).toBe(false);
    expect(isRustOnlyFlagSyntax('(?P<word>ERROR)')).toBe(false);
    expect(isRustOnlyFlagSyntax('[unclosed')).toBe(false);
  });
});
