/**
 * 前端访问凭据管理：后端启用令牌时自动附带凭据。
 *
 * 令牌从 URL `?token=` 读取一次，写入当前标签页 sessionStorage 并立即从地址栏移除；
 * 后续 REST 请求附带 `Authorization: Bearer`，WebSocket 附带 `?token=`。
 * 令牌不写入 localStorage，也不输出到日志。
 */

const TOKEN_QUERY = 'token';
const TOKEN_STORAGE_KEY = 'loglayer.authToken';

let cachedToken: string | null | undefined;

/** 测试辅助：清除模块内缓存的令牌（不修改 sessionStorage/URL）。 */
export function resetAuthTokenCache(): void {
  cachedToken = undefined;
}

function readTokenFromLocation(): string | null {
  const params = new URLSearchParams(window.location.search);
  const fromQuery = params.get(TOKEN_QUERY);
  if (!fromQuery) return null;
  try {
    window.sessionStorage.setItem(TOKEN_STORAGE_KEY, fromQuery);
  } catch {
    // 隐私模式/配额不足：仅保留内存令牌
  }
  params.delete(TOKEN_QUERY);
  const query = params.toString();
  const nextUrl = `${window.location.pathname}${query ? `?${query}` : ''}${window.location.hash}`;
  try {
    window.history.replaceState(null, '', nextUrl);
  } catch {
    // 地址栏清理失败不影响请求鉴权
  }
  return fromQuery;
}

export function getAuthToken(): string | null {
  if (cachedToken !== undefined) return cachedToken;
  cachedToken = null;
  if (typeof window === 'undefined') return null;
  try {
    const fromUrl = readTokenFromLocation();
    if (fromUrl) {
      cachedToken = fromUrl;
      return cachedToken;
    }
    const stored = window.sessionStorage.getItem(TOKEN_STORAGE_KEY);
    cachedToken = stored || null;
  } catch {
    cachedToken = cachedToken ?? null;
  }
  return cachedToken;
}

export function authHeaders(extra: Record<string, string> = {}): Record<string, string> {
  const token = getAuthToken();
  return token ? { ...extra, Authorization: `Bearer ${token}` } : { ...extra };
}

/** 统一鉴权 fetch：令牌存在时合并 Authorization 头，保留调用方已有 headers。 */
export function apiFetch(input: RequestInfo | URL, init: RequestInit = {}): Promise<Response> {
  const token = getAuthToken();
  if (!token) return fetch(input, init);
  const headers = new Headers(init.headers);
  headers.set('Authorization', `Bearer ${token}`);
  return fetch(input, { ...init, headers });
}

/** 为 WebSocket URL 追加 token 查询参数（浏览器 WebSocket 不支持自定义头）。 */
export function authWebSocketUrl(baseUrl: string): string {
  const token = getAuthToken();
  if (!token) return baseUrl;
  const separator = baseUrl.includes('?') ? '&' : '?';
  return `${baseUrl}${separator}token=${encodeURIComponent(token)}`;
}
