import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

describe('bridge_client 访问凭据', () => {
  beforeEach(() => {
    vi.resetModules();
    window.sessionStorage.clear();
    window.history.replaceState(null, '', '/');
  });

  afterEach(() => {
    vi.unstubAllGlobals();
    window.history.replaceState(null, '', '/');
  });

  it('requestJson 从 URL 令牌读取并附加 Authorization 头', async () => {
    window.history.replaceState(null, '', '/?token=bridge-token');
    const fetchMock = vi.fn().mockResolvedValue(
      new Response(JSON.stringify({ ok: true }), {
        status: 200,
        headers: { 'Content-Type': 'application/json' },
      }),
    );
    vi.stubGlobal('fetch', fetchMock);
    const { requestJson } = await import('./bridge_client');

    await requestJson('ok', { method: 'GET' });

    const init = fetchMock.mock.calls[0][1] as RequestInit;
    expect(new Headers(init.headers).get('Authorization')).toBe('Bearer bridge-token');
    expect(window.location.search).toBe('');
  });

  it('WebSocket 建连携带 token 查询参数', async () => {
    window.history.replaceState(null, '', '/?token=ws-token');
    const sockets: string[] = [];
    class FakeWebSocket {
      onopen: (() => void) | null = null;
      onerror: ((event: unknown) => void) | null = null;
      onmessage: ((event: unknown) => void) | null = null;
      onclose: (() => void) | null = null;
      constructor(url: string) {
        sockets.push(url);
      }
      close() {}
    }
    vi.stubGlobal('WebSocket', FakeWebSocket);
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue(
        new Response(JSON.stringify({}), {
          status: 200,
          headers: { 'Content-Type': 'application/json' },
        }),
      ),
    );
    const { ensureBridge } = await import('./bridge_client');

    await ensureBridge();

    expect(sockets.length).toBeGreaterThan(0);
    expect(sockets[0]).toContain('/ws?token=ws-token');
  });
});
