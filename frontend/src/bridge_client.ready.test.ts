import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

class FakeWebSocket {
  static instances: FakeWebSocket[] = [];
  onopen: (() => void) | null = null;
  onerror: ((event: unknown) => void) | null = null;
  onmessage: ((event: unknown) => void) | null = null;
  onclose: (() => void) | null = null;

  constructor(public url: string) {
    FakeWebSocket.instances.push(this);
  }

  close() {}
}

describe('WebBridge ready 握手', () => {
  beforeEach(() => {
    vi.resetModules();
    vi.useFakeTimers();
    FakeWebSocket.instances = [];
    vi.stubGlobal('WebSocket', FakeWebSocket);
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it('等待 WebSocket open 后再 POST /api/ready', async () => {
    const fetchMock = vi.fn().mockResolvedValue(
      new Response('true', {
        status: 200,
        headers: { 'Content-Type': 'application/json' },
      }),
    );
    vi.stubGlobal('fetch', fetchMock);
    const module = await import('./bridge_client');
    const api = await module.initBridge();
    if (!api) throw new Error('bridge init failed');

    const readyPromise = api.ready();
    await vi.advanceTimersByTimeAsync(50);
    expect(fetchMock).not.toHaveBeenCalled();

    FakeWebSocket.instances[0].onopen?.();
    await readyPromise;

    expect(fetchMock).toHaveBeenCalledWith(
      expect.stringMatching(/\/api\/ready$/),
      expect.objectContaining({ method: 'POST' }),
    );
  });

  it('WebSocket 未连接时超时兜底仍发送 ready', async () => {
    const fetchMock = vi.fn().mockResolvedValue(
      new Response('true', {
        status: 200,
        headers: { 'Content-Type': 'application/json' },
      }),
    );
    vi.stubGlobal('fetch', fetchMock);
    const module = await import('./bridge_client');
    const api = await module.initBridge();
    if (!api) throw new Error('bridge init failed');

    const readyPromise = api.ready();
    await vi.advanceTimersByTimeAsync(5000);
    await readyPromise;

    expect(fetchMock).toHaveBeenCalledWith(
      expect.stringMatching(/\/api\/ready$/),
      expect.objectContaining({ method: 'POST' }),
    );
  });
});
