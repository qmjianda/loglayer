import { afterEach, describe, expect, it, vi } from 'vitest';
import { BridgeHttpError, ensureBridge, requestJson, setFileEncoding } from './bridge_client';

afterEach(() => {
  vi.unstubAllGlobals();
});

describe('requestJson', () => {
  it('HTTP 500 抛出带 status/endpoint 的 BridgeHttpError', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(new Response('fail', { status: 500 })));

    await expect(requestJson('broken', { method: 'GET' })).rejects.toMatchObject({
      name: 'BridgeHttpError',
      status: 500,
      endpoint: 'broken',
    });
  });

  it('200 但非 JSON 抛出 BridgeHttpError', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue(
        new Response('not-json', {
          status: 200,
          headers: { 'Content-Type': 'text/plain' },
        }),
      ),
    );

    await expect(requestJson('text', { method: 'GET' })).rejects.toBeInstanceOf(BridgeHttpError);
  });

  it('读取 body 被取消时保留 AbortError，不包装成 BridgeHttpError', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue({
        ok: true,
        status: 200,
        json: () => Promise.reject(new DOMException('aborted', 'AbortError')),
      }),
    );

    await expect(requestJson('aborted', { method: 'GET' })).rejects.toMatchObject({
      name: 'AbortError',
    });
  });

  it('200 JSON 返回解析结果', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue(
        new Response(JSON.stringify({ ok: true }), {
          status: 200,
          headers: { 'Content-Type': 'application/json' },
        }),
      ),
    );

    await expect(requestJson('ok', { method: 'GET' })).resolves.toEqual({ ok: true });
  });
});

describe('setFileEncoding', () => {
  it('通过桥接 POST /api/set_file_encoding 并返回成功结果', async () => {
    class FakeWebSocket {
      onopen: (() => void) | null = null;
      onerror: ((event: unknown) => void) | null = null;
      onmessage: ((event: unknown) => void) | null = null;
      onclose: (() => void) | null = null;
      close() {}
    }
    vi.stubGlobal('WebSocket', FakeWebSocket);
    const fetchMock = vi.fn().mockImplementation(() =>
      Promise.resolve(
        new Response(JSON.stringify(true), {
          status: 200,
          headers: { 'Content-Type': 'application/json' },
        }),
      ),
    );
    vi.stubGlobal('fetch', fetchMock);

    const bridge = await ensureBridge();
    if (!bridge) throw new Error('bridge init failed');
    await expect(bridge.set_file_encoding('f1', 'gbk')).resolves.toBe(true);
    expect(fetchMock).toHaveBeenCalledWith(
      expect.stringMatching(/\/api\/set_file_encoding$/),
      expect.objectContaining({
        method: 'POST',
        body: JSON.stringify({ file_id: 'f1', encoding: 'gbk' }),
      }),
    );

    await expect(setFileEncoding('f1', 'auto')).resolves.toBe(true);
  });

  it('请求失败时返回 false', async () => {
    const consoleError = vi.spyOn(console, 'error').mockImplementation(() => {});
    try {
      vi.stubGlobal('fetch', vi.fn().mockRejectedValue(new Error('network')));
      await expect(setFileEncoding('f1', 'gbk')).resolves.toBe(false);
    } finally {
      consoleError.mockRestore();
    }
  });
});
