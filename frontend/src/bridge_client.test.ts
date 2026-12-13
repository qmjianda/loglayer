import { afterEach, describe, expect, it, vi } from 'vitest';
import { BridgeHttpError, requestJson } from './bridge_client';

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
