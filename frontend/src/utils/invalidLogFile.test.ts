import { describe, expect, it } from 'vitest';
import {
  normalizeConversionOperation,
  normalizeOpenFileResult,
  normalizeStartConversionResult,
  normalizeTextInspection,
} from './invalidLogFile';

const sha256 = 'a'.repeat(64);

function validInspection() {
  return {
    schemaVersion: 1,
    status: 'invalid_text',
    encoding: 'utf-8',
    encodingLabel: 'UTF-8',
    requestedEncoding: 'utf-8',
    invalidBytes: 2,
    nulCount: 1,
    maxInvalidSpan: 1,
    samples: ['byteOffset=10', 123],
    convertible: true,
    policies: [
      { id: 'replace-invalid-nul-v1', label: '替换', description: '规则', lossy: true },
      { id: '' },
    ],
    candidateEncodings: [
      { id: 'utf-8', label: 'UTF-8' },
      { id: 'utf-8', label: '重复' },
      { id: 1 },
    ],
    preview: 'ERROR \ufffd\u2400',
    previewTruncated: false,
    snapshot: {
      path: '/logs/app.log',
      device: 1,
      inode: 2,
      size: 100,
      mtimeMs: 1000,
      cutoffByte: 100,
      sha256,
    },
  };
}

describe('invalidLogFile normalization', () => {
  it('规范化合法检查结果并过滤非法字段', () => {
    const normalized = normalizeTextInspection(validInspection());
    expect(normalized).not.toBeNull();
    expect(normalized?.samples).toEqual(['byteOffset=10']);
    expect(normalized?.policies).toHaveLength(1);
    expect(normalized?.candidateEncodings).toEqual([{ id: 'utf-8', label: 'UTF-8' }]);
    expect(normalized?.snapshot?.sha256).toBe(sha256);
  });

  it('拒绝缺失状态/编码或非法快照', () => {
    expect(normalizeTextInspection(null)).toBeNull();
    expect(normalizeTextInspection([])).toBeNull();
    expect(normalizeTextInspection({ status: 'unknown', encoding: 'utf-8' })).toBeNull();
    const badSnapshot = { ...validInspection(), snapshot: { sha256: 'bad', cutoffByte: -1 } };
    expect(normalizeTextInspection(badSnapshot)?.snapshot).toBeNull();
  });

  it('422 打开结果保留错误码与检查数据', () => {
    const result = normalizeOpenFileResult({
      ok: false,
      code: 'invalid_text_file',
      status: 'invalid_text',
      inspection: validInspection(),
    });
    expect(result.ok).toBe(false);
    expect(result.code).toBe('invalid_text_file');
    expect(result.inspection?.convertible).toBe(true);
    expect(normalizeOpenFileResult(false)).toEqual({ ok: false, code: 'open_failed' });
    expect(normalizeOpenFileResult('bad')).toEqual({ ok: false, code: 'open_failed' });
  });

  it('转换操作限制进度并校验状态', () => {
    const operation = normalizeConversionOperation({
      operationId: 'conv-1',
      status: 'running',
      progress: 2,
      result: { ok: true, outputPath: '/out/a.log', extra: 1 },
    });
    expect(operation?.progress).toBe(1);
    expect(operation?.result).toEqual({
      ok: true,
      outputPath: '/out/a.log',
      outputFile: undefined,
      extra: 1,
    });
    expect(normalizeConversionOperation({ operationId: 'conv-1', status: 'bogus' })).toBeNull();
  });

  it('启动转换结果保留失败码与检查详情', () => {
    const result = normalizeStartConversionResult({
      ok: false,
      code: 'invalid_snapshot',
      status: 'invalid_text',
      inspection: validInspection(),
    });
    expect(result.ok).toBe(false);
    expect(result.code).toBe('invalid_snapshot');
    expect(result.status).toBe('invalid_text');
    expect(result.inspection?.status).toBe('invalid_text');
    expect(normalizeStartConversionResult(null)).toEqual({ ok: false, code: 'invalid_response' });
  });
});

import { formatPreviewText } from './invalidLogFile';

describe('formatPreviewText', () => {
  it('保留可见文本与换行，转义控制字符和双向控制符', () => {
    expect(formatPreviewText('ERROR \ufffd\u2400\n\tok')).toBe('ERROR \ufffd\u2400\n\tok');
    expect(formatPreviewText('a\u0007b\u202ec\u2066d\u200fe\u2028f')).toBe(
      'a\\x07b\\u202ec\\u2066d\\u200fe\\u2028f',
    );
    expect(formatPreviewText('<script>alert(1)</script>')).toBe('<script>alert(1)</script>');
  });
});
