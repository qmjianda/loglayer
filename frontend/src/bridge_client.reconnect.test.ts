import { afterEach, describe, expect, it, vi } from 'vitest';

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

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
  FakeWebSocket.instances = [];
});

describe('WebBridge 重连信号与打开文件查询', () => {
  it('首次连接不触发 reconnected，断线重连成功后触发一次', async () => {
    vi.useFakeTimers();
    vi.stubGlobal('WebSocket', FakeWebSocket);
    const module = await import('./bridge_client');
    const api = await module.initBridge();
    if (!api) throw new Error('bridge init failed');
    const listener = vi.fn();
    (api as unknown as { reconnected: { connect: (cb: () => void) => void } }).reconnected.connect(
      listener,
    );

    expect(FakeWebSocket.instances).toHaveLength(1);
    FakeWebSocket.instances[0].onopen?.();
    expect(listener).not.toHaveBeenCalled();

    FakeWebSocket.instances[0].onclose?.();
    await vi.advanceTimersByTimeAsync(2000);
    expect(FakeWebSocket.instances).toHaveLength(2);
    FakeWebSocket.instances[1].onopen?.();
    expect(listener).toHaveBeenCalledTimes(1);
  });

  it('get_open_file_ids 解析后端 file_ids 响应', async () => {
    vi.stubGlobal('WebSocket', FakeWebSocket);
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue(
        new Response(JSON.stringify({ file_ids: ['a', 'b'] }), {
          status: 200,
          headers: { 'Content-Type': 'application/json' },
        }),
      ),
    );
    const module = await import('./bridge_client');
    const api = await module.initBridge();
    if (!api) throw new Error('bridge init failed');

    await expect(api.get_open_file_ids()).resolves.toEqual(['a', 'b']);
  });

  it('getOpenFileIds 在请求失败时返回 null', async () => {
    vi.stubGlobal('WebSocket', FakeWebSocket);
    const consoleError = vi.spyOn(console, 'error').mockImplementation(() => {});
    vi.stubGlobal('fetch', vi.fn().mockRejectedValue(new Error('network')));
    try {
      const module = await import('./bridge_client');
      await module.initBridge();
      await expect(module.getOpenFileIds()).resolves.toBeNull();
    } finally {
      consoleError.mockRestore();
    }
  });
});
