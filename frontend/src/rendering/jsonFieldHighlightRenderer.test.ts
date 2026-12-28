import { afterEach, describe, expect, it, vi } from 'vitest';
import { JSON_FIELD_HIGHLIGHT_TYPE } from './jsonHighlightRenderer';
import { getRenderer, renderLayers, renderWithIsolation } from './registry';

const T = JSON_FIELD_HIGHLIGHT_TYPE;

function tintOf(content: string, config: unknown) {
  return renderWithIsolation(T, content, config).rowStyle?.backgroundColor;
}

afterEach(() => {
  vi.restoreAllMocks();
});

describe('JSON 字段高亮渲染器', () => {
  it('注册为渲染器并经错误隔离调用', () => {
    expect(getRenderer(T)).toBeDefined();
    const result = renderWithIsolation(T, '{"level":"ERROR"}', {
      field: 'level',
      operator: 'equals',
      value: 'ERROR',
    });
    expect(result.segments).toEqual([]);
    expect(result.rowStyle).toEqual({ backgroundColor: 'rgba(239, 68, 68, 0.2)' });
  });

  it('显式颜色与不透明度生效，默认 opacity 为 20', () => {
    const content = '{"level":"ERROR"}';
    expect(tintOf(content, { field: 'level', value: 'ERROR', color: '#ff0000', opacity: 40 })).toBe(
      'rgba(255, 0, 0, 0.4)',
    );
    expect(tintOf(content, { field: 'level', value: 'ERROR', color: '#0f0' })).toBe(
      'rgba(0, 255, 0, 0.2)',
    );
  });

  it('非 hex 颜色保留原色，缺失颜色使用默认红色', () => {
    const content = '{"a":1}';
    expect(tintOf(content, { field: 'a', value: '1', color: 'rgb(1, 2, 3)' })).toBe('rgb(1, 2, 3)');
    expect(tintOf(content, { field: 'a', value: '1' })).toBe('rgba(239, 68, 68, 0.2)');
  });

  it('regex 条件支持后端宽松正则语法', () => {
    const content = '{"level":"error"}';
    expect(
      tintOf(content, { field: 'level', operator: 'regex', value: '(?i)ERROR' }),
    ).toBeDefined();
    expect(
      tintOf(content, { field: 'level', operator: 'regex', value: '(?i)(?P<level>ERROR)' }),
    ).toBeDefined();
    expect(
      tintOf(content, { field: 'level', operator: 'regex', value: '(?i)WARN' }),
    ).toBeUndefined();
  });

  it('支持嵌套字段与数组下标', () => {
    const content = '{"items":[{"id":1},{"id":2}]}';
    expect(tintOf(content, { field: 'items.1.id', operator: 'gt', value: '1' })).toBeDefined();
    expect(tintOf(content, { field: 'items.0.id', operator: 'gt', value: '1' })).toBeUndefined();
    expect(tintOf(content, { field: 'items.1.id', operator: 'exists' })).toBeDefined();
    expect(tintOf(content, { field: 'items.2.id', operator: 'exists' })).toBeUndefined();
    expect(tintOf(content, { field: 'items.notDigit', operator: 'exists' })).toBeUndefined();
  });

  it('支持键名本身包含点号（字面键优先）', () => {
    const content =
      '{"k8s.pod":"api-1","nested":{"a.b":2},"a":{"b":1},"a.b":3,"items":[{"k8s.pod":"x"}]}';
    expect(tintOf(content, { field: 'k8s.pod', operator: 'equals', value: 'api-1' })).toBeDefined();
    expect(tintOf(content, { field: 'nested.a.b', operator: 'equals', value: '2' })).toBeDefined();
    expect(
      tintOf(content, { field: 'items.0.k8s.pod', operator: 'equals', value: 'x' }),
    ).toBeDefined();
    // 同一路径同时匹配嵌套结构与字面键时，字面键优先
    expect(tintOf(content, { field: 'a.b', operator: 'equals', value: '3' })).toBeDefined();
    expect(tintOf(content, { field: 'a.b', operator: 'equals', value: '1' })).toBeUndefined();
    expect(tintOf(content, { field: 'items.1.k8s.pod', operator: 'exists' })).toBeUndefined();
  });

  it('gt/lt 仅比较数值且为严格比较', () => {
    const slow = '{"duration_ms":1200}';
    const boundary = '{"duration_ms":500}';
    const stringValue = '{"duration_ms":"1200"}';
    expect(tintOf(slow, { field: 'duration_ms', operator: 'gt', value: '500' })).toBeDefined();
    expect(
      tintOf(boundary, { field: 'duration_ms', operator: 'gt', value: '500' }),
    ).toBeUndefined();
    expect(tintOf(slow, { field: 'duration_ms', operator: 'lt', value: '500' })).toBeUndefined();
    expect(
      tintOf(stringValue, { field: 'duration_ms', operator: 'gt', value: '500' }),
    ).toBeUndefined();
    expect(tintOf('{"ok":true}', { field: 'ok', operator: 'gt', value: '0' })).toBeUndefined();
    expect(tintOf(slow, { field: 'duration_ms', operator: 'gt', value: 'abc' })).toBeUndefined();
    expect(tintOf(slow, { field: 'duration_ms', operator: 'gt', value: '' })).toBeUndefined();
    expect(tintOf(slow, { field: 'duration_ms', operator: 'lt', value: '1e999' })).toBeUndefined();
    expect(tintOf(slow, { field: 'duration_ms', operator: 'gt', value: '1e309' })).toBeUndefined();
  });

  it('equals 支持字符串忽略大小写、布尔、null 与数值', () => {
    const content = '{"level":"ERROR","ok":true,"none":null,"count":5}';
    expect(
      tintOf(content, { field: 'level', operator: 'equals', value: 'error', ignoreCase: true }),
    ).toBeDefined();
    expect(
      tintOf(content, { field: 'level', operator: 'equals', value: 'error', ignoreCase: false }),
    ).toBeUndefined();
    expect(tintOf(content, { field: 'ok', operator: 'equals', value: 'true' })).toBeDefined();
    expect(tintOf(content, { field: 'none', operator: 'equals', value: 'null' })).toBeDefined();
    expect(tintOf(content, { field: 'count', operator: 'equals', value: '5' })).toBeDefined();
    expect(tintOf(content, { field: 'count', operator: 'equals', value: '6' })).toBeUndefined();
  });

  it('数值 equals 接受等价数字表示，字符串保持字符串语义', () => {
    const content = '{"int":1,"float":1.0,"str":"1.0"}';
    expect(tintOf(content, { field: 'int', operator: 'equals', value: '1.0' })).toBeDefined();
    expect(tintOf(content, { field: 'int', operator: 'equals', value: '1e0' })).toBeDefined();
    expect(tintOf(content, { field: 'float', operator: 'equals', value: '1' })).toBeDefined();
    expect(tintOf(content, { field: 'float', operator: 'equals', value: '1e0' })).toBeDefined();
    expect(tintOf(content, { field: 'int', operator: 'equals', value: '1.5' })).toBeUndefined();
    expect(tintOf(content, { field: 'int', operator: 'equals', value: 'abc' })).toBeUndefined();
    expect(tintOf(content, { field: 'str', operator: 'equals', value: '1' })).toBeUndefined();
    expect(tintOf(content, { field: 'str', operator: 'equals', value: '1.0' })).toBeDefined();
  });

  it('contains 仅对字符串生效并支持 ignoreCase', () => {
    const content = '{"msg":"Request Timeout happened","n":5}';
    expect(
      tintOf(content, { field: 'msg', operator: 'contains', value: 'timeout', ignoreCase: true }),
    ).toBeDefined();
    expect(
      tintOf(content, { field: 'msg', operator: 'contains', value: 'timeout', ignoreCase: false }),
    ).toBeUndefined();
    expect(tintOf(content, { field: 'n', operator: 'contains', value: '5' })).toBeUndefined();
  });

  it('regex 仅对字符串生效，非法正则安全不匹配', () => {
    const content = '{"msg":"Request timeout","n":123}';
    expect(tintOf(content, { field: 'msg', operator: 'regex', value: '^Request' })).toBeDefined();
    expect(tintOf(content, { field: 'msg', operator: 'regex', value: 'timeout$' })).toBeDefined();
    expect(tintOf(content, { field: 'n', operator: 'regex', value: '\\d+' })).toBeUndefined();
    expect(() =>
      renderWithIsolation(T, content, { field: 'msg', operator: 'regex', value: '[' }),
    ).not.toThrow();
    expect(tintOf(content, { field: 'msg', operator: 'regex', value: '[' })).toBeUndefined();
  });

  it('exists 匹配字段存在（含 null），不存在的字段不匹配', () => {
    const content = '{"level":null,"nested":{"a":1}}';
    expect(tintOf(content, { field: 'level', operator: 'exists' })).toBeDefined();
    expect(tintOf(content, { field: 'nested.a', operator: 'exists' })).toBeDefined();
    expect(tintOf(content, { field: 'missing', operator: 'exists' })).toBeUndefined();
    expect(tintOf('{"a":1}', { field: 'a.b', operator: 'exists' })).toBeUndefined();
  });

  it('非 JSON 行、非法或不完整配置不产出样式且不抛错', () => {
    const validConfig = { field: 'a', operator: 'equals', value: '1' };
    for (const content of ['plain', '[1,2]', '{broken', '"str"', '123', '']) {
      expect(tintOf(content, validConfig)).toBeUndefined();
    }
    const badConfigs = [
      null,
      'bad',
      {},
      { field: '', value: '1' },
      { field: 'a', operator: 'unknown', value: '1' },
      { field: 'a', operator: 'equals', value: '' },
      { field: 'a', operator: 'contains', value: '' },
    ];
    for (const config of badConfigs) {
      expect(() => renderWithIsolation(T, '{"a":"1"}', config)).not.toThrow();
      expect(tintOf('{"a":"1"}', config)).toBeUndefined();
    }
  });

  it('renderLayers 缓存复用：相同内容与配置不重复解析 JSON', () => {
    const content = '{"cacheKey":"json-highlight-lru-unique"}';
    const config = { field: 'cacheKey', operator: 'exists' };
    const signature = JSON.stringify([config]);
    const parseSpy = vi.spyOn(JSON, 'parse');

    renderLayers([T], content, [config], signature);
    const callsAfterFirst = parseSpy.mock.calls.length;
    expect(callsAfterFirst).toBeGreaterThan(0);

    renderLayers([T], content, [config], signature);
    expect(parseSpy.mock.calls.length).toBe(callsAfterFirst);
  });
});
