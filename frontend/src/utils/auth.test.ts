import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { authWebSocketUrl, getAuthToken, resetAuthTokenCache } from './auth';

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

  it('authWebSocketUrl 在存在 fragment 时把 token 放在 # 之前', () => {
    window.history.replaceState(null, '', '/?token=abc123');
    resetAuthTokenCache();
    expect(authWebSocketUrl('ws://127.0.0.1:12345/rpc?x=1#frag')).toBe(
      'ws://127.0.0.1:12345/rpc?x=1&token=abc123#frag',
    );
    expect(authWebSocketUrl('ws://127.0.0.1:12345/rpc#frag')).toBe(
      'ws://127.0.0.1:12345/rpc?token=abc123#frag',
    );
  });

  it('authWebSocketUrl 在存在令牌时附加 token 查询参数', () => {
    expect(authWebSocketUrl('ws://127.0.0.1:12345/rpc')).toBe('ws://127.0.0.1:12345/rpc');

    window.history.replaceState(null, '', '/?token=abc123');
    resetAuthTokenCache();
    expect(authWebSocketUrl('ws://127.0.0.1:12345/rpc')).toBe(
      'ws://127.0.0.1:12345/rpc?token=abc123',
    );
  });
});
