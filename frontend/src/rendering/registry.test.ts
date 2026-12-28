/**
 * 渲染器快照测试（2.11）：给定 content/config → segments/rowStyle 精确比对。
 * 覆盖 HIGHLIGHT / ROWTINT / LEVEL 内置渲染器、错误隔离降级与 renderLayers 组合。
 */
import { describe, it, expect } from 'vitest';
import {
  renderWithIsolation,
  renderLayers,
  getRenderer,
  getLevelMatcher,
  registerWidgetRenderer,
  renderWidgetWithIsolation,
  getWidgetRenderer,
} from './registry';
import type { WidgetRenderInput } from '../hooks/usePluginWidgets';
import type { RenderResult } from './types';

const widgetInput: WidgetRenderInput = {
  data: { text: 'healthy' },
  config: {},
  widget: {
    type: 'WIDGET_STATUS',
    plugin_id: 'acme.status',
    display_name: 'Status',
    description: '',
    slot: 'statusbar',
    renderer_id: 'test.metric',
    config: {},
    role: 'statusbar',
    refresh_interval: 0,
  },
};

describe('固定 widget renderer', () => {
  it('unknown renderer degrades locally', () => {
    expect(renderWidgetWithIsolation('missing.renderer', widgetInput)).toBeUndefined();
  });

  it('isolates renderer failures', () => {
    registerWidgetRenderer('test.failure', () => {
      throw new Error('broken');
    });
    expect(renderWidgetWithIsolation('test.failure', widgetInput)).toEqual({});
  });
});

describe('HIGHLIGHT 渲染器', () => {
  it('按 query 字面量匹配产出精确 segments（大小写不敏感）', () => {
    const r = renderWithIsolation('HIGHLIGHT', 'ERROR happened at step 5 ERROR', {
      query: 'ERROR',
      color: '#ff0000',
      opacity: 80,
    });
    expect(r.segments).toEqual([
      { start: 0, end: 5, color: '#ff0000', opacity: 80, isSearch: false },
      { start: 25, end: 30, color: '#ff0000', opacity: 80, isSearch: false },
    ]);
    expect(r.rowStyle).toBeUndefined();
  });

  it('大小写敏感配置生效', () => {
    const r = renderWithIsolation('HIGHLIGHT', 'error ERROR', {
      query: 'error',
      caseSensitive: true,
      color: '#0f0',
    });
    expect(r.segments).toHaveLength(1);
    expect(r.segments[0]).toMatchObject({ start: 0, end: 5 });
  });

  it('空 query 返回空 segments（不抛错）', () => {
    const r = renderWithIsolation('HIGHLIGHT', 'content', { query: '' });
    expect(r.segments).toEqual([]);
  });

  it('regex 模式按 pattern 匹配', () => {
    const r = renderWithIsolation('HIGHLIGHT', 'abc123def456', {
      query: '\\d+',
      regex: true,
      color: '#0ff',
    });
    expect(r.segments.map((s) => s.start)).toEqual([3, 9]);
  });

  it('wholeWord 仅匹配完整词', () => {
    const r = renderWithIsolation('HIGHLIGHT', 'cat scatter cat', {
      query: 'cat',
      wholeWord: true,
      color: '#f00',
    });
    // 首尾 cat 匹配，scatter 中的 cat 不匹配
    expect(r.segments).toHaveLength(2);
    expect(r.segments.map((seg) => [seg.start, seg.end])).toEqual([
      [0, 3],
      [12, 15],
    ]);
  });

  it('wholeWord 使用 Unicode 词字符边界（与后端一致）', () => {
    const cjkInside = renderWithIsolation('HIGHLIGHT', '发生ERROR报错', {
      query: 'ERROR',
      wholeWord: true,
      color: '#f00',
    });
    expect(cjkInside.segments).toEqual([]);

    const punctBoundary = renderWithIsolation('HIGHLIGHT', '，ERROR！', {
      query: 'ERROR',
      wholeWord: true,
      color: '#f00',
    });
    expect(punctBoundary.segments.map((seg) => [seg.start, seg.end])).toEqual([[1, 6]]);

    const tintInside = renderWithIsolation('ROWTINT', '发生ERROR报错', {
      query: 'ERROR',
      wholeWord: true,
      color: '#f00',
    });
    expect(tintInside.rowStyle).toBeUndefined();
  });
});

describe('ROWTINT 渲染器', () => {
  it('匹配则整行着色，不产出 segments', () => {
    const r = renderWithIsolation('ROWTINT', 'something ERROR here', {
      query: 'ERROR',
      color: '#00ff00',
    });
    expect(r.segments).toEqual([]);
    expect(r.rowStyle).toEqual({ backgroundColor: 'rgba(0, 255, 0, 0.2)' });
  });

  it('不匹配返回空 rowStyle', () => {
    const r = renderWithIsolation('ROWTINT', 'no match here', {
      query: 'MISSING',
      color: '#00ff00',
    });
    expect(r.segments).toEqual([]);
    expect(r.rowStyle).toBeUndefined();
  });

  it('显式 opacity 转为 rgba 并随配置变化', () => {
    const r = renderWithIsolation('ROWTINT', 'slow request', {
      query: 'slow',
      color: '#ff0000',
      opacity: 45,
    });
    expect(r.rowStyle).toEqual({ backgroundColor: 'rgba(255, 0, 0, 0.45)' });

    const r2 = renderWithIsolation('ROWTINT', 'slow request', {
      query: 'slow',
      color: '#ff0000',
      opacity: 10,
    });
    expect(r2.rowStyle).toEqual({ backgroundColor: 'rgba(255, 0, 0, 0.1)' });
  });

  it('opacity 支持数字字符串、边界夹取与非法值回退', () => {
    const base = { query: 'hit', color: '#0f0' };
    expect(renderWithIsolation('ROWTINT', 'hit', { ...base, opacity: '30' }).rowStyle).toEqual({
      backgroundColor: 'rgba(0, 255, 0, 0.3)',
    });
    expect(renderWithIsolation('ROWTINT', 'hit', { ...base, opacity: 150 }).rowStyle).toEqual({
      backgroundColor: 'rgba(0, 255, 0, 1)',
    });
    expect(renderWithIsolation('ROWTINT', 'hit', { ...base, opacity: -10 }).rowStyle).toEqual({
      backgroundColor: 'rgba(0, 255, 0, 0)',
    });
    expect(renderWithIsolation('ROWTINT', 'hit', { ...base, opacity: 'abc' }).rowStyle).toEqual({
      backgroundColor: 'rgba(0, 255, 0, 0.2)',
    });
  });

  it('非 hex 颜色保留原色而不丢失行样式', () => {
    const r = renderWithIsolation('ROWTINT', 'hit', {
      query: 'hit',
      color: 'rgb(1, 2, 3)',
      opacity: 20,
    });
    expect(r.rowStyle).toEqual({ backgroundColor: 'rgb(1, 2, 3)' });
  });
});

describe('LEVEL 渲染器', () => {
  it('默认配色高亮日志级别', () => {
    const r = renderWithIsolation('LEVEL', '2026-01-01 [ERROR] boom', {});
    expect(r.segments.length).toBeGreaterThanOrEqual(1);
    const seg = r.segments[0];
    expect(seg.color).toBe('#ef4444'); // ERROR 默认红色
    expect(seg.isSearch).toBe(false);
  });

  it('整词匹配，不误伤子串', () => {
    const r = renderWithIsolation('LEVEL', 'ERRORS are many', {});
    expect(r.segments).toEqual([]); // ERROR 后跟 S，非整词
  });

  it('LEVEL 整词边界遵循 Unicode 词字符（中文词内不误高亮）', () => {
    expect(renderWithIsolation('LEVEL', '错误ERROR报错', {}).segments).toEqual([]);
    const bounded = renderWithIsolation('LEVEL', '，ERROR！', {});
    expect(bounded.segments.map((seg) => [seg.start, seg.end])).toEqual([[1, 6]]);
  });

  it('复用编译后的级别正则并跨渲染重置 lastIndex', () => {
    const same = getLevelMatcher('ERROR');
    expect(getLevelMatcher('ERROR')).toBe(same);
    expect(getLevelMatcher('WARN')).not.toBe(same);

    const content = 'error [ERROR] WARN';
    const first = renderWithIsolation('LEVEL', content, {});
    const second = renderWithIsolation('LEVEL', content, {});
    expect(second.segments).toEqual(first.segments);
    expect(first.segments.filter((seg) => seg.color === '#ef4444')).toHaveLength(2);
    expect(first.segments.find((seg) => seg.color === '#f59e0b')).toMatchObject({
      start: 14,
      end: 18,
    });
  });

  it('级别正则缓存命中刷新最近使用并淘汰最久未用级别', () => {
    const prefix = 'LRU_EVICT_LEVEL_';
    const first = getLevelMatcher(`${prefix}0`);
    const second = getLevelMatcher(`${prefix}1`);
    for (let i = 2; i < 64; i += 1) {
      getLevelMatcher(`${prefix}${i}`);
    }
    // 命中刷新首个级别，缓存满后再插入新级别应淘汰长期未用的第二个
    expect(getLevelMatcher(`${prefix}0`)).toBe(first);
    getLevelMatcher(`${prefix}64`);
    expect(getLevelMatcher(`${prefix}0`)).toBe(first);
    expect(getLevelMatcher(`${prefix}1`)).not.toBe(second);
  });

  it('自定义 levels 仅高亮配置级别，非法 levels 回退默认', () => {
    const onlyWarn = renderWithIsolation('LEVEL', 'ERROR WARN', { levels: ['WARN'] });
    expect(onlyWarn.segments).toHaveLength(1);
    expect(onlyWarn.segments[0]).toMatchObject({ color: '#f59e0b', start: 6, end: 10 });

    const fallback = renderWithIsolation('LEVEL', 'ERROR', {
      levels: 'bad' as unknown as string[],
    });
    expect(fallback.segments).toHaveLength(1);
    expect(fallback.segments[0].color).toBe('#ef4444');
  });

  it('级别字符串包含正则元字符时按字面量匹配', () => {
    const r = renderWithIsolation('LEVEL', 'E+R EEE', { levels: ['E+R'] });
    expect(r.segments).toHaveLength(1);
    expect(r.segments[0]).toMatchObject({ start: 0, end: 3 });
  });
});

describe('错误隔离与未注册类型', () => {
  it('未注册类型降级为 no-op', () => {
    const r = renderWithIsolation('NOT_REGISTERED', 'any', { query: 'x' });
    expect(r.segments).toEqual([]);
    expect(r.rowStyle).toBeUndefined();
  });

  it('非法正则降级为 no-op（不抛错）', () => {
    const r = renderWithIsolation('HIGHLIGHT', 'content', {
      query: '([unclosed',
      regex: true,
      color: '#f00',
    });
    expect(r.segments).toEqual([]);
  });

  it('getRenderer 对未注册类型返回 undefined', () => {
    expect(getRenderer('NOPE')).toBeUndefined();
    expect(getRenderer('HIGHLIGHT')).toBeDefined();
  });
});

describe('renderLayers 组合', () => {
  it('聚合多个图层的 segments 与 rowStyle', () => {
    const content = 'ERROR at step 5';
    const r = renderLayers(['HIGHLIGHT', 'ROWTINT'], content, [
      { query: 'ERROR', color: '#ff0000' },
      { query: 'step', color: '#00ff00' },
    ]);
    expect(r.segments).toHaveLength(1);
    expect(r.segments[0]).toMatchObject({ start: 0, end: 5, color: '#ff0000' });
    expect(r.rowStyle).toEqual({ backgroundColor: 'rgba(0, 255, 0, 0.2)' });
  });

  it('单个图层失败不影响其他图层', () => {
    const content = 'ERROR here';
    const r = renderLayers(['HIGHLIGHT', 'BAD_RENDERER', 'ROWTINT'], content, [
      { query: 'ERROR', color: '#ff0000' },
      { query: 'x' },
      { query: 'here', color: '#00ff00' },
    ]);
    expect(r.segments).toHaveLength(1);
    expect(r.rowStyle).toEqual({ backgroundColor: 'rgba(0, 255, 0, 0.2)' });
  });

  it('返回类型为 RenderResult（segments + rowStyle）', () => {
    const r: RenderResult = renderLayers([], 'content', []);
    expect(r.segments).toEqual([]);
    expect(r.rowStyle).toBeUndefined();
  });

  it('不同图层类型即使配置与计划签名相同也不串用缓存', () => {
    const content = 'CACHE_TYPE_COLLISION_ERROR hit';
    const config = { query: 'ERROR', color: '#00ff00' };
    const signature = JSON.stringify([config]);
    const start = content.indexOf('ERROR');

    const tint = renderLayers(['ROWTINT'], content, [config], signature);
    expect(tint.rowStyle).toEqual({ backgroundColor: 'rgba(0, 255, 0, 0.2)' });
    expect(tint.segments).toEqual([]);

    const highlight = renderLayers(['HIGHLIGHT'], content, [config], signature);
    expect(highlight.segments).toHaveLength(1);
    expect(highlight.segments[0]).toMatchObject({
      start,
      end: start + 'ERROR'.length,
      color: '#00ff00',
    });
    expect(highlight.rowStyle).toBeUndefined();
  });
});

describe('宽松正则（后端语法）本地高亮兼容', () => {
  it('内联标志 (?i) 覆盖大小写敏感配置', () => {
    const r = renderWithIsolation('HIGHLIGHT', 'error ERROR', {
      query: '(?i)ERROR',
      regex: true,
      caseSensitive: true,
      color: '#f00',
    });
    expect(r.segments.map((s) => [s.start, s.end])).toEqual([
      [0, 5],
      [6, 11],
    ]);
  });

  it('(?-i) 关闭默认大小写不敏感', () => {
    const r = renderWithIsolation('HIGHLIGHT', 'error ERROR', {
      query: '(?-i)ERROR',
      regex: true,
      color: '#f00',
    });
    expect(r.segments.map((s) => [s.start, s.end])).toEqual([[6, 11]]);
  });

  it('命名捕获组 (?P<name>...) 转换后正常高亮', () => {
    const r = renderWithIsolation('HIGHLIGHT', 'xx ERROR yy', {
      query: '(?P<word>ERROR)',
      regex: true,
      color: '#0f0',
    });
    expect(r.segments.map((s) => [s.start, s.end])).toEqual([[3, 8]]);
  });

  it('ROWTINT 与 wholeWord 组合支持宽松正则', () => {
    const tinted = renderWithIsolation('ROWTINT', 'xx ERROR yy', {
      query: '(?i)ERROR',
      regex: true,
      color: '#0f0',
    });
    expect(tinted.rowStyle).toBeDefined();
    const whole = renderWithIsolation('HIGHLIGHT', 'xERROR ERROR', {
      query: '(?i)ERROR',
      regex: true,
      wholeWord: true,
      color: '#0f0',
    });
    expect(whole.segments.map((s) => [s.start, s.end])).toEqual([[7, 12]]);
  });

  it('非法宽松正则仍降级为 no-op', () => {
    const r = renderWithIsolation('HIGHLIGHT', 'ERROR', {
      query: '(?i)[',
      regex: true,
    });
    expect(r.segments).toEqual([]);
  });
});

describe('插件静态边界（无动态代码加载）', () => {
  const widgetInput = (rendererId: string, text = 'plugin-text') => ({
    data: { text },
    config: {},
    widget: {
      type: 'W_P',
      plugin_id: 'acme.p',
      display_name: 'P',
      description: '',
      slot: 'statusbar' as const,
      renderer_id: rendererId,
      config: {},
      role: 'statusbar' as const,
      refresh_interval: 0,
    },
  });

  it('远程/路径形态的 renderer_id 不被加载，降级为 undefined', () => {
    expect(
      renderWidgetWithIsolation(
        'http://evil.example/x.js',
        widgetInput('http://evil.example/x.js'),
      ),
    ).toBeUndefined();
    expect(
      renderWidgetWithIsolation('../plugins/evil', widgetInput('../plugins/evil')),
    ).toBeUndefined();
    expect(getWidgetRenderer('http://evil.example/x.js')).toBeUndefined();
  });

  it('新视觉能力必须先在应用 registry 注册，之后 manifest 才能引用', () => {
    expect(renderWidgetWithIsolation('future.trend', widgetInput('future.trend'))).toBeUndefined();
    registerWidgetRenderer('future.trend', ({ data }) => ({ text: `[${data.text}]` }));
    expect(renderWidgetWithIsolation('future.trend', widgetInput('future.trend'))?.text).toBe(
      '[plugin-text]',
    );
  });

  it('未知字段进入 extra，不产生任何执行通道', () => {
    expect(renderWidgetWithIsolation('', widgetInput('', 'x'))).toBeUndefined();
  });
});
