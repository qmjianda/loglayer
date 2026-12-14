import { describe, expect, it } from 'vitest';
import { AUTO_ENCODING_VALUE, ENCODING_OPTIONS, encodingSourceLabel } from './encodings';

describe('encodings 常量', () => {
  it('编码选项包含主要编码且 id 唯一', () => {
    const values = ENCODING_OPTIONS.map((item) => item.value);
    expect(new Set(values).size).toBe(values.length);
    expect(values).toEqual(
      expect.arrayContaining([
        'utf-8',
        'utf-16-le',
        'utf-16-be',
        'gbk',
        'gb18030',
        'big5',
        'shift_jis',
        'euc-jp',
        'euc-kr',
        'windows-1252',
        'windows-1251',
      ]),
    );
    expect(AUTO_ENCODING_VALUE).toBe('auto');
  });

  it('编码来源标签覆盖所有来源', () => {
    expect(encodingSourceLabel('user')).toBe('手动选择');
    expect(encodingSourceLabel('bom')).toBe('BOM 检测');
    expect(encodingSourceLabel('detected')).toBe('自动检测');
    expect(encodingSourceLabel('utf-16')).toBe('自动检测');
    expect(encodingSourceLabel('utf-8')).toBe('自动检测');
    expect(encodingSourceLabel('fallback')).toBe('默认');
    expect(encodingSourceLabel(undefined)).toBe('自动检测');
  });
});
