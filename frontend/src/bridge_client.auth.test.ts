import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { resetAuthTokenCache } from './utils/auth';
import { ensureBridge, resetRpcClientForTests } from './bridge_client';
import { FakeRpcSocket } from './test/fakeRpcSocket';

describe('类型化桥接访问凭据', () => {
  beforeEach(() => {
    resetAuthTokenCache();
    resetRpcClientForTests();
    FakeRpcSocket.reset();
    window.sessionStorage.clear();
    window.history.replaceState(null, '', '/');
    vi.stubGlobal('WebSocket', FakeRpcSocket);
  });

  afterEach(() => {
    resetRpcClientForTests();
    resetAuthTokenCache();
    vi.unstubAllGlobals();
    window.history.replaceState(null, '', '/');
  });

  it('RPC WebSocket 建连携带 token 查询参数并清理地址栏', async () => {
    window.history.replaceState(null, '', '/?token=ws-token');
    await ensureBridge();
    expect(FakeRpcSocket.instances.length).toBeGreaterThan(0);
    expect(FakeRpcSocket.instances[0].url).toContain('/rpc?token=ws-token');
    expect(window.location.search).toBe('');
  });
});
