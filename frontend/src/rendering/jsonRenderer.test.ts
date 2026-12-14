import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  JSON_KEY_COLOR,
  JSON_STRUCTURED_TYPE,
  JSON_VALUE_COLOR,
  jsonStructuredRenderer,
} from './jsonRenderer';
import { buildLayerPlan } from './layerPlan';
import { renderLayers, renderWithIsolation } from './registry';
import { LayerType } from '../types';
import type { LogLayer } from '../types';

afterEach(() => {
  vi.restoreAllMocks();
});

describe('JSON Lines 结构化渲染器', () => {
  it('区分 key 与 value 分段且位置准确', () => {
    const content = '{"level":"ERROR","count":42,"ok":true,"empty":null}';

    const result = jsonStructuredRenderer(content, {});
    const pieces = result.segments.map((segment) => ({
      text: content.slice(segment.start, segment.end),
      color: segment.color,
    }));

    expect(pieces).toEqual(
      expect.arrayContaining([
        { text: '"level"', color: JSON_KEY_COLOR },
        { text: '"ERROR"', color: JSON_VALUE_COLOR },
        { text: '"count"', color: JSON_KEY_COLOR },
        { text: '42', color: JSON_VALUE_COLOR },
        { text: 'true', color: JSON_VALUE_COLOR },
        { text: 'null', color: JSON_VALUE_COLOR },
      ]),
    );
    expect(result.rowStyle).toBeUndefined();
  });

  it('非 JSON、数组与标量行返回空结果，保持原文本渲染', () => {
    for (const content of ['plain text', '{broken', '[1, 2]', '"string"', '123', '']) {
      const result = jsonStructuredRenderer(content, {});
      expect(result.segments).toEqual([]);
      expect(result.rowStyle).toBeUndefined();
    }
  });

  it('非法配置不抛错并使用默认颜色', () => {
    const content = '{"level":"ERROR"}';
    expect(() => jsonStructuredRenderer(content, null)).not.toThrow();
    expect(() => jsonStructuredRenderer(content, 'bad')).not.toThrow();
    expect(() => jsonStructuredRenderer(content, { keyColor: 123, valueColor: {} })).not.toThrow();

    const segments = jsonStructuredRenderer(content, { keyColor: 123 }).segments;
    expect(segments.some((segment) => segment.color === JSON_KEY_COLOR)).toBe(true);
  });

  it('允许配置自定义 key/value 颜色', () => {
    const content = '{"level":"ERROR"}';
    const result = jsonStructuredRenderer(content, {
      keyColor: '#ff0000',
      valueColor: '#00ff00',
    });
    const colors = result.segments.map((segment) => segment.color);
    expect(colors).toContain('#ff0000');
    expect(colors).toContain('#00ff00');
  });

  it('注册为 JSON_STRUCTURED 渲染器并经错误隔离调用', () => {
    const content = '{"level":"ERROR"}';
    const result = renderWithIsolation(JSON_STRUCTURED_TYPE, content, {});
    expect(result.segments.length).toBeGreaterThan(0);
  });

  it('复用 renderLayers 缓存：相同内容不重复解析', () => {
    const content = '{"cacheKey":"render-cache-unique-case"}';
    const parseSpy = vi.spyOn(JSON, 'parse');
    const signature = '[]';

    renderLayers([JSON_STRUCTURED_TYPE], content, [{}], signature);
    const callsAfterFirst = parseSpy.mock.calls.length;
    expect(callsAfterFirst).toBeGreaterThan(0);

    renderLayers([JSON_STRUCTURED_TYPE], content, [{}], signature);
    expect(parseSpy.mock.calls.length).toBe(callsAfterFirst);
  });
});

describe('buildLayerPlan JSON Lines 自动渲染', () => {
  it('jsonLines 为 true 时自动追加结构化渲染器', () => {
    const plan = buildLayerPlan([], true);
    expect(plan.types).toEqual([JSON_STRUCTURED_TYPE]);
    expect(plan.configs).toEqual([{}]);
  });

  it('保留用户图层并追加结构化渲染器', () => {
    const layers: LogLayer[] = [
      {
        id: 'h1',
        name: '高亮',
        type: LayerType.HIGHLIGHT,
        enabled: true,
        config: { query: 'ERROR' },
      },
    ];
    const plan = buildLayerPlan(layers, true);
    expect(plan.types).toEqual([LayerType.HIGHLIGHT, JSON_STRUCTURED_TYPE]);
    expect(plan.configs).toEqual([{ query: 'ERROR' }, {}]);
  });

  it('纯文本文件不追加结构化渲染器', () => {
    expect(buildLayerPlan([], false).types).toEqual([]);
    expect(buildLayerPlan([], false).types).not.toContain(JSON_STRUCTURED_TYPE);
  });
});
