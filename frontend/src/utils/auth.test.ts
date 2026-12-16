import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { apiFetch, authHeaders, authWebSocketUrl, getAuthToken, resetAuthTokenCache } from './auth';

const TOKEN_STORAGE_KEY = 'loglayer.authToken';

describe('auth token 管理', () => {
  beforeEach(() => {
    resetAuthTokenCache();
    window.sessionStorage.clear();
    window.localStorage.clear();
    window.history.replaceState(null, '', '/');
  });

  afterEach(() => {
    vi.unstubAllGlobals();
    resetAuthTokenCache();
  });

  it('从查询参数提取令牌、写入 sessionStorage 并从地址栏移除', () => {
    window.history.replaceState(null, '', '/?token=abc123&foo=1');

    expect(getAuthToken()).toBe('abc123');
    expect(window.location.search).toBe('?foo=1');
    expect(window.sessionStorage.getItem(TOKEN_STORAGE_KEY)).toBe('abc123');
    expect(window.localStorage.getItem(TOKEN_STORAGE_KEY)).toBeNull();
  });

  it('刷新后从 sessionStorage 恢复令牌', () => {
    window.sessionStorage.setItem(TOKEN_STORAGE_KEY, 'stored-token');

    expect(getAuthToken()).toBe('stored-token');
  });

  it('无令牌时返回 null 且不写入任何存储', () => {
    expect(getAuthToken()).toBeNull();
    expect(window.sessionStorage.getItem(TOKEN_STORAGE_KEY)).toBeNull();
  });

  it('authHeaders 在存在令牌时附加 Bearer 头并保留已有头', () => {
    window.history.replaceState(null, '', '/?token=abc123');

    const headers = authHeaders({ 'Content-Type': 'application/json' });
    expect(headers).toMatchObject({
      'Content-Type': 'application/json',
      Authorization: 'Bearer abc123',
    });
  });

  it('apiFetch 自动附带 Authorization，无令牌时不附加', async () => {
    const fetchMock = vi.fn().mockResolvedValue(new Response('{}', { status: 200 }));
    vi.stubGlobal('fetch', fetchMock);

    await apiFetch('/api/encodings', { method: 'GET' });
    const noTokenInit = fetchMock.mock.calls[0][1] as RequestInit;
    expect(new Headers(noTokenInit.headers).has('Authorization')).toBe(false);

    window.history.replaceState(null, '', '/?token=abc123');
    resetAuthTokenCache();
    await apiFetch('/api/encodings', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: '{}',
    });
    const tokenInit = fetchMock.mock.calls[1][1] as RequestInit;
    const headers = new Headers(tokenInit.headers);
    expect(headers.get('Authorization')).toBe('Bearer abc123');
    expect(headers.get('Content-Type')).toBe('application/json');
  });

  it('authWebSocketUrl 在存在令牌时附加 token 查询参数', () => {
    expect(authWebSocketUrl('ws://127.0.0.1:12345/ws')).toBe('ws://127.0.0.1:12345/ws');

    window.history.replaceState(null, '', '/?token=abc123');
    resetAuthTokenCache();
    expect(authWebSocketUrl('ws://127.0.0.1:12345/ws')).toBe(
      'ws://127.0.0.1:12345/ws?token=abc123',
    );
  });
});
