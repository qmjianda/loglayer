import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  BridgeHttpError,
  cancelInvalidLogConversion,
  getInvalidLogConversion,
  inspectTextFile,
  openFileDetailed,
  setFileEncodingDetailed,
  startInvalidLogConversion,
} from './bridge_client';
import type { TextInspection } from './utils/invalidLogFile';

const inspection: TextInspection = {
  schemaVersion: 1,
  status: 'invalid_text',
  encoding: 'utf-8',
  encodingLabel: 'UTF-8',
  requestedEncoding: 'utf-8',
  invalidBytes: 1,
  nulCount: 1,
  maxInvalidSpan: 1,
  samples: [],
  convertible: true,
  policies: [{ id: 'replace-invalid-nul-v1', label: '替换', description: '规则', lossy: true }],
  candidateEncodings: [],
  preview: 'ERROR \ufffd\u2400',
  previewTruncated: false,
  snapshot: {
    path: '/logs/bad.log',
    device: 1,
    inode: 2,
    size: 10,
    mtimeMs: 1,
    cutoffByte: 10,
    sha256: 'b'.repeat(64),
  },
};

function jsonResponse(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { 'Content-Type': 'application/json' },
  });
}

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe('openFileDetailed', () => {
  it('422 返回结构化非法检查结果而不是抛网络错误', async () => {
    const fetchMock = vi.fn().mockResolvedValue(
      jsonResponse(
        {
          ok: false,
          code: 'invalid_text_file',
          status: 'invalid_text',
          inspection,
        },
        422,
      ),
    );
    vi.stubGlobal('fetch', fetchMock);
    const result = await openFileDetailed('f1', '/logs/bad.log', 'utf-8');
    expect(result.ok).toBe(false);
    expect(result.code).toBe('invalid_text_file');
    expect(result.inspection?.convertible).toBe(true);
    expect(fetchMock).toHaveBeenCalledWith(
      expect.stringMatching(/\/api\/open_file$/),
      expect.objectContaining({ method: 'POST' }),
    );
  });

  it('500 不伪装成非法文件而是抛 BridgeHttpError', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(jsonResponse({ detail: 'boom' }, 500)));
    await expect(openFileDetailed('f1', '/logs/a.log')).rejects.toBeInstanceOf(BridgeHttpError);
  });
});

describe('inspectTextFile', () => {
  it('返回规范化检查结果', async () => {
    const fetchMock = vi.fn().mockResolvedValue(jsonResponse(inspection));
    vi.stubGlobal('fetch', fetchMock);
    const result = await inspectTextFile('/logs/bad.log', 'gbk');
    expect(result.status).toBe('invalid_text');
    expect(fetchMock).toHaveBeenCalledWith(
      expect.stringMatching(/\/api\/inspect_text_file$/),
      expect.objectContaining({
        body: JSON.stringify({ file_path: '/logs/bad.log', encoding: 'gbk' }),
      }),
    );
  });

  it('服务端错误信息透传到 BridgeHttpError', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue(jsonResponse({ error: 'Unsupported encoding' }, 422)),
    );
    await expect(inspectTextFile('/logs/a.log', 'bad')).rejects.toMatchObject({
      name: 'BridgeHttpError',
      status: 422,
      message: 'Unsupported encoding',
    });
  });

  it('畸形响应抛 BridgeHttpError', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(jsonResponse({ status: 'weird' })));
    await expect(inspectTextFile('/logs/a.log')).rejects.toBeInstanceOf(BridgeHttpError);
  });
});

describe('invalid log conversion APIs', () => {
  it('缺少快照时本地直接拒绝，不发请求', async () => {
    const fetchMock = vi.fn();
    vi.stubGlobal('fetch', fetchMock);
    const result = await startInvalidLogConversion(
      '/logs/bad.log',
      { ...inspection, snapshot: null },
      'replace-invalid-nul-v1',
    );
    expect(result).toEqual({ ok: false, code: 'invalid_snapshot' });
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it('提交转换携带路径、编码、策略和确认快照并解析操作', async () => {
    const fetchMock = vi.fn().mockResolvedValue(
      jsonResponse({
        ok: true,
        operation: { operationId: 'conv-1', status: 'queued', progress: 0 },
      }),
    );
    vi.stubGlobal('fetch', fetchMock);
    const result = await startInvalidLogConversion(
      '/logs/bad.log',
      inspection,
      'replace-invalid-nul-v1',
    );
    expect(result.ok).toBe(true);
    expect(result.operation?.operationId).toBe('conv-1');
    expect(fetchMock).toHaveBeenCalledWith(
      expect.stringMatching(/\/api\/convert_invalid_log$/),
      expect.objectContaining({
        body: JSON.stringify({
          file_path: '/logs/bad.log',
          encoding: 'utf-8',
          policy_id: 'replace-invalid-nul-v1',
          snapshot: inspection.snapshot,
        }),
      }),
    );
  });

  it('只读/越权拒绝转换为 BridgeHttpError', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(jsonResponse({ detail: 'read only' }, 403)));
    await expect(
      startInvalidLogConversion('/logs/bad.log', inspection, 'replace-invalid-nul-v1'),
    ).rejects.toMatchObject({ status: 403 });
  });

  it('轮询转换结果并校验状态字段', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue(
        jsonResponse({
          operationId: 'conv-1',
          status: 'succeeded',
          progress: 1,
          result: { ok: true, outputPath: '/out/x.log', outputFile: 'x.log' },
        }),
      ),
    );
    const current = await getInvalidLogConversion('conv-1');
    expect(current.status).toBe('succeeded');
    expect(current.result?.outputPath).toBe('/out/x.log');

    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue(jsonResponse({ operationId: 'conv-1', status: 'bogus' })),
    );
    await expect(getInvalidLogConversion('conv-1')).rejects.toBeInstanceOf(BridgeHttpError);
  });

  it('取消转换 POST operation_id 并允许空/终端结果', async () => {
    const fetchMock = vi.fn().mockResolvedValue(
      jsonResponse({
        operationId: 'conv-1',
        status: 'cancelled',
        progress: 0.2,
      }),
    );
    vi.stubGlobal('fetch', fetchMock);
    const result = await cancelInvalidLogConversion('conv-1');
    expect(result?.status).toBe('cancelled');
    expect(fetchMock).toHaveBeenCalledWith(
      expect.stringMatching(/\/api\/convert_invalid_log\/cancel$/),
      expect.objectContaining({ body: JSON.stringify({ operation_id: 'conv-1' }) }),
    );

    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(jsonResponse(null)));
    await expect(cancelInvalidLogConversion('conv-1')).resolves.toBeNull();
  });
});

describe('setFileEncodingDetailed', () => {
  it('成功请求返回 ok', async () => {
    const fetchMock = vi.fn().mockResolvedValue(jsonResponse(true));
    vi.stubGlobal('fetch', fetchMock);
    await expect(setFileEncodingDetailed('f1', 'gbk')).resolves.toEqual({ ok: true });
    expect(fetchMock).toHaveBeenCalledWith(
      expect.stringMatching(/\/api\/set_file_encoding$/),
      expect.objectContaining({
        body: JSON.stringify({ file_id: 'f1', encoding: 'gbk' }),
      }),
    );
  });

  it('422 保留编码不匹配状态与候选编码', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue(
        jsonResponse(
          {
            ok: false,
            code: 'encoding_mismatch',
            status: 'encoding_mismatch',
            inspection: { ...inspection, status: 'encoding_mismatch' },
          },
          422,
        ),
      ),
    );
    const result = await setFileEncodingDetailed('f1', 'utf-8');
    expect(result.ok).toBe(false);
    expect(result.status).toBe('encoding_mismatch');
    expect(result.inspection?.encoding).toBe('utf-8');
  });
});
