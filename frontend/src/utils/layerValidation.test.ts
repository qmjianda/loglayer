import { describe, expect, it } from 'vitest';
import { LayerType } from '../types';
import { getLayerConfigIssues } from './layerValidation';

describe('getLayerConfigIssues 文本类图层', () => {
  it('FILTER 空值与非法正则提示', () => {
    expect(getLayerConfigIssues(LayerType.FILTER, {})).toContain('未填写搜索模式');
    expect(getLayerConfigIssues(LayerType.FILTER, { query: 'ERROR' })).toEqual([]);
    expect(getLayerConfigIssues(LayerType.FILTER, { query: '[', regex: true })).toEqual([
      '正则表达式无效',
    ]);
    // 非正则模式下方括号按字面量处理
    expect(getLayerConfigIssues(LayerType.FILTER, { query: '[', regex: false })).toEqual([]);
  });

  it('TRANSFORM 空值与非法正则提示', () => {
    expect(getLayerConfigIssues(LayerType.TRANSFORM, {})).toContain('未填写查找内容');
    expect(getLayerConfigIssues(LayerType.TRANSFORM, { find: 'foo' })).toEqual([]);
    expect(getLayerConfigIssues(LayerType.TRANSFORM, { find: '[', regex: true })).toEqual([
      '正则表达式无效',
    ]);
  });

  it('HIGHLIGHT / ROWTINT 空值与非法正则提示', () => {
    expect(getLayerConfigIssues(LayerType.HIGHLIGHT, {})).toContain('未填写匹配内容');
    expect(getLayerConfigIssues(LayerType.ROWTINT, {})).toContain('未填写匹配内容');
    expect(getLayerConfigIssues(LayerType.HIGHLIGHT, { query: 'ERROR' })).toEqual([]);
    expect(getLayerConfigIssues(LayerType.HIGHLIGHT, { query: '[', regex: true })).toEqual([
      '正则表达式无效',
    ]);
    expect(getLayerConfigIssues(LayerType.ROWTINT, { query: '[', regex: true })).toEqual([
      '正则表达式无效',
    ]);
  });
});

describe('getLayerConfigIssues JSON 字段图层', () => {
  it('字段/值/运算符/正则/数值校验', () => {
    expect(getLayerConfigIssues(LayerType.JSON_FIELD, {})).toEqual([
      '未填写字段路径',
      '未填写匹配值',
    ]);
    expect(
      getLayerConfigIssues(LayerType.JSON_FIELD, { field: 'level', operator: 'exists' }),
    ).toEqual([]);
    expect(
      getLayerConfigIssues(LayerType.JSON_FIELD, {
        field: 'level',
        operator: 'equals',
        value: 'ERROR',
      }),
    ).toEqual([]);
    expect(
      getLayerConfigIssues(LayerType.JSON_FIELD, {
        field: 'level',
        value: 'ERROR',
      }),
    ).toEqual([]);
    expect(
      getLayerConfigIssues(LayerType.JSON_FIELD, { field: 'level', operator: 'equals' }),
    ).toEqual(['未填写匹配值']);
    expect(
      getLayerConfigIssues(LayerType.JSON_FIELD, {
        field: 'level',
        operator: 'regex',
        value: '[',
      }),
    ).toEqual(['正则表达式无效']);
    expect(
      getLayerConfigIssues(LayerType.JSON_FIELD, {
        field: 'duration',
        operator: 'gt',
        value: 'abc',
      }),
    ).toEqual(['大于/小于需要有效数值']);
    expect(
      getLayerConfigIssues(LayerType.JSON_FIELD, {
        field: 'duration',
        operator: 'lt',
        value: ' 12.5 ',
      }),
    ).toEqual([]);
    for (const overflow of ['1e999', '-1e999', '+1E999', '1e309']) {
      expect(
        getLayerConfigIssues(LayerType.JSON_FIELD, {
          field: 'duration',
          operator: 'gt',
          value: overflow,
        }),
      ).toEqual(['大于/小于需要有效数值']);
    }
    expect(
      getLayerConfigIssues(LayerType.JSON_FIELD, {
        field: 'level',
        operator: 'wat',
        value: 'x',
      }),
    ).toEqual(['未知运算符']);
  });

  it('JSON_FIELD_HIGHLIGHT 使用同样校验规则', () => {
    expect(
      getLayerConfigIssues(LayerType.JSON_FIELD_HIGHLIGHT, {
        field: 'level',
        operator: 'exists',
      }),
    ).toEqual([]);
    expect(
      getLayerConfigIssues(LayerType.JSON_FIELD_HIGHLIGHT, {
        field: 'level',
        operator: 'contains',
        value: '',
      }),
    ).toEqual(['未填写匹配值']);
  });
});

describe('getLayerConfigIssues 时间/范围/等级图层', () => {
  it('TIME_RANGE 时间正则缺失或非法', () => {
    expect(getLayerConfigIssues(LayerType.TIME_RANGE, {})).toEqual([]);
    expect(
      getLayerConfigIssues(LayerType.TIME_RANGE, {
        pattern: '^(\\d{4}-\\d{2}-\\d{2})',
        start: '',
        end: '',
      }),
    ).toEqual([]);
    expect(getLayerConfigIssues(LayerType.TIME_RANGE, { pattern: '' })).toEqual(['未填写时间正则']);
    expect(getLayerConfigIssues(LayerType.TIME_RANGE, { pattern: '[' })).toEqual([
      '时间正则表达式无效',
    ]);
  });

  it('TIME_RANGE 时间格式校验常用 strptime 指令', () => {
    const base = { pattern: '^(\\d{4}-\\d{2}-\\d{2})' };
    for (const format of ['%Y-%m-%d %H:%M:%S', '%Y-%m-%dT%H:%M:%S.%f%z', '%%Y']) {
      expect(getLayerConfigIssues(LayerType.TIME_RANGE, { ...base, format })).toEqual([]);
    }
    expect(getLayerConfigIssues(LayerType.TIME_RANGE, { ...base, format: '%Q' })).toEqual([
      '时间格式无效',
    ]);
    expect(getLayerConfigIssues(LayerType.TIME_RANGE, { ...base, format: '%Y-%m-%d %' })).toEqual([
      '时间格式无效',
    ]);
    expect(getLayerConfigIssues(LayerType.TIME_RANGE, { ...base, format: '' })).toEqual([
      '未填写时间格式',
    ]);
    // 未提供 format 时使用 schema 默认值；无 pattern 时不做格式提示
    expect(getLayerConfigIssues(LayerType.TIME_RANGE, base)).toEqual([]);
    expect(getLayerConfigIssues(LayerType.TIME_RANGE, { format: '%Q' })).toEqual([]);
  });

  it('TIME_RANGE_FILTER 时间边界格式校验', () => {
    expect(getLayerConfigIssues(LayerType.TIME_RANGE_FILTER, {})).toEqual([]);
    expect(
      getLayerConfigIssues(LayerType.TIME_RANGE_FILTER, {
        start_time: '2024-01-01T00:00:00',
        end_time: '2024-12-31 23:59:59',
      }),
    ).toEqual([]);
    expect(
      getLayerConfigIssues(LayerType.TIME_RANGE_FILTER, {
        start_time: '01/15/2024 10:00:00',
        end_time: '1705312200',
      }),
    ).toEqual([]);
    expect(getLayerConfigIssues(LayerType.TIME_RANGE_FILTER, { start_time: 'not-a-date' })).toEqual(
      ['开始时间格式无效'],
    );
    expect(getLayerConfigIssues(LayerType.TIME_RANGE_FILTER, { end_time: '2024-13-40' })).toEqual([
      '结束时间格式无效',
    ]);
  });

  it('TIME_RANGE_FILTER 接受时区后缀与逗号毫秒并严格校验日期', () => {
    for (const start_time of [
      '2024-01-01T00:00:00Z',
      '2024-01-01T00:00:00+08:00',
      '2024-01-01T00:00:00.123+0800',
      '2024-01-01 10:00:00,123',
    ]) {
      expect(getLayerConfigIssues(LayerType.TIME_RANGE_FILTER, { start_time })).toEqual([]);
    }
    expect(
      getLayerConfigIssues(LayerType.TIME_RANGE_FILTER, {
        start_time: '2024-02-30T10:00:00',
      }),
    ).toEqual(['开始时间格式无效']);
    expect(
      getLayerConfigIssues(LayerType.TIME_RANGE_FILTER, {
        end_time: '2024-01-01T24:00:00',
      }),
    ).toEqual(['结束时间格式无效']);
    // 数值边界仅接受后端支持的 10 位秒 / 13 位毫秒 Unix 时间戳，任意数字不得静默通过
    for (const validUnix of ['1705312200', '1705312245123']) {
      expect(getLayerConfigIssues(LayerType.TIME_RANGE_FILTER, { start_time: validUnix })).toEqual(
        [],
      );
    }
    for (const invalidNumeric of ['123', '1.5', '-1705312200', '1e9', '17053122000']) {
      expect(
        getLayerConfigIssues(LayerType.TIME_RANGE_FILTER, { start_time: invalidNumeric }),
      ).toEqual(['开始时间格式无效']);
    }
  });

  it('RELATIVE_TIME_FILTER 数值与单位校验', () => {
    expect(getLayerConfigIssues(LayerType.RELATIVE_TIME_FILTER, {})).toEqual([]);
    expect(
      getLayerConfigIssues(LayerType.RELATIVE_TIME_FILTER, { unit: 'hours', value: '2' }),
    ).toEqual([]);
    expect(
      getLayerConfigIssues(LayerType.RELATIVE_TIME_FILTER, { unit: 'minutes', value: '0' }),
    ).toEqual(['时间数值需为正数']);
    expect(
      getLayerConfigIssues(LayerType.RELATIVE_TIME_FILTER, { unit: 'hours', value: '-1' }),
    ).toEqual(['时间数值需为正数']);
    expect(
      getLayerConfigIssues(LayerType.RELATIVE_TIME_FILTER, { unit: 'hours', value: 'abc' }),
    ).toEqual(['时间数值需为正数']);
    for (const overflow of ['1e999', '-1e999', '1e309']) {
      expect(
        getLayerConfigIssues(LayerType.RELATIVE_TIME_FILTER, { unit: 'hours', value: overflow }),
      ).toEqual(['时间数值需为正数']);
    }
    expect(
      getLayerConfigIssues(LayerType.RELATIVE_TIME_FILTER, { unit: 'weeks', value: '2' }),
    ).toEqual(['时间单位无效']);
    expect(
      getLayerConfigIssues(LayerType.RELATIVE_TIME_FILTER, {
        unit: 'hours',
        value: '2',
        anchor: 'latest',
      }),
    ).toEqual([]);
    expect(
      getLayerConfigIssues(LayerType.RELATIVE_TIME_FILTER, {
        unit: 'hours',
        value: '2',
        anchor: 'weeks',
      }),
    ).toEqual(['时间基准无效']);
  });

  it('RANGE 行号与倒置校验', () => {
    expect(getLayerConfigIssues(LayerType.RANGE, {})).toEqual([]);
    expect(getLayerConfigIssues(LayerType.RANGE, { start: '1', end: '100' })).toEqual([]);
    expect(getLayerConfigIssues(LayerType.RANGE, { start: 10, end: 5 })).toEqual([
      '开始行号大于结束行号',
    ]);
    expect(getLayerConfigIssues(LayerType.RANGE, { start: 0, end: 10 })).toEqual([
      '行号需为正整数',
    ]);
    expect(getLayerConfigIssues(LayerType.RANGE, { start: 'abc', end: 10 })).toEqual([
      '行号需为正整数',
    ]);
  });

  it('LEVEL 空选择提示', () => {
    expect(getLayerConfigIssues(LayerType.LEVEL, {})).toEqual([]);
    expect(getLayerConfigIssues(LayerType.LEVEL, { levels: ['ERROR'] })).toEqual([]);
    expect(getLayerConfigIssues(LayerType.LEVEL, { levels: [] })).toEqual([
      '未选择任何日志等级（会隐藏所有日志）',
    ]);
  });

  it('文件夹、系统层与未知插件类型不误报，空配置安全', () => {
    expect(getLayerConfigIssues(LayerType.FOLDER, {})).toEqual([]);
    expect(getLayerConfigIssues(LayerType.BOOKMARK, {})).toEqual([]);
    expect(getLayerConfigIssues('acme:custom', { bad: 1 })).toEqual([]);
    expect(() => getLayerConfigIssues(LayerType.HIGHLIGHT, undefined)).not.toThrow();
    expect(getLayerConfigIssues(LayerType.HIGHLIGHT, null)).toContain('未填写匹配内容');
  });

  it('按执行引擎校验正则：宽松语法统一兼容，普通非法表达式继续提示', () => {
    expect(
      getLayerConfigIssues(LayerType.FILTER, { query: '(?P<word>ERROR)', regex: true }),
    ).toEqual([]);
    expect(getLayerConfigIssues(LayerType.TRANSFORM, { find: '(?i)error', regex: true })).toEqual(
      [],
    );
    expect(
      getLayerConfigIssues(LayerType.JSON_FIELD, {
        field: 'level',
        operator: 'regex',
        value: '(?P<level>ERROR)',
      }),
    ).toEqual([]);
    expect(getLayerConfigIssues(LayerType.TIME_RANGE, { pattern: '(?i)^(\\d{4})' })).toEqual([]);

    // 渲染层本地 JS 高亮已支持同一组宽松语法，校验不再误报。
    expect(
      getLayerConfigIssues(LayerType.HIGHLIGHT, { query: '(?P<word>ERROR)', regex: true }),
    ).toEqual([]);
    expect(getLayerConfigIssues(LayerType.HIGHLIGHT, { query: '(?i)ERROR', regex: true })).toEqual(
      [],
    );
    expect(
      getLayerConfigIssues(LayerType.JSON_FIELD_HIGHLIGHT, {
        field: 'level',
        operator: 'regex',
        value: '(?P<level>ERROR)',
      }),
    ).toEqual([]);
    // 宽松语法内部仍有非法表达式时必须提示，不能因包含 (?i) 前缀直接跳过校验。
    expect(getLayerConfigIssues(LayerType.FILTER, { query: '(?i)[', regex: true })).toEqual([
      '正则表达式无效',
    ]);
    expect(getLayerConfigIssues(LayerType.HIGHLIGHT, { query: '(?i)[', regex: true })).toEqual([
      '正则表达式无效',
    ]);
    expect(getLayerConfigIssues(LayerType.FILTER, { query: '[', regex: true })).toEqual([
      '正则表达式无效',
    ]);
  });
});
