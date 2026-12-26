import { describe, expect, it } from 'vitest';
import { mapEngineSegments, parseRowBackgroundToken } from './styleToken';

describe('引擎 style_token 映射', () => {
  it('高亮段 token 映射为既有 HighlightSegment', () => {
    const content = 'ERROR happened at step 5 ERROR';
    const segments = mapEngineSegments(content, [
      { start: 0, end: 5, styleToken: 'highlight|#ff0000|80|0' },
      { start: 25, end: 30, styleToken: 'highlight|#ff0000|80|1' },
    ]);
    expect(segments).toEqual([
      { start: 0, end: 5, color: '#ff0000', opacity: 80, isSearch: false },
      { start: 25, end: 30, color: '#ff0000', opacity: 80, isSearch: true },
    ]);
  });

  it('UTF-8 字节范围正确转换为 UTF-16 code unit 索引', () => {
    const content = '错误 ERROR';
    // 两个中文字符各 3 字节，空格 1 字节，ERROR 从字节 7 到 12；UTF-16 从 3 到 8
    const segments = mapEngineSegments(content, [
      { start: 7, end: 12, styleToken: 'highlight|#ef4444|100|0' },
    ]);
    expect(segments).toHaveLength(1);
    expect(content.slice(segments[0].start, segments[0].end)).toBe('ERROR');
  });

  it('行背景 token 映射为原有 tintBackground 语义', () => {
    expect(parseRowBackgroundToken('rowtint|#00ff00|20')).toBe('rgba(0, 255, 0, 0.2)');
    expect(parseRowBackgroundToken('rowtint|#00ff00|150')).toBe('rgba(0, 255, 0, 1)');
    expect(parseRowBackgroundToken('rowtint|red|50')).toBe('red');
    expect(parseRowBackgroundToken('bad')).toBeUndefined();
    expect(parseRowBackgroundToken(null)).toBeUndefined();
  });
});
