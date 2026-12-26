import { afterEach, describe, expect, it } from 'vitest';
import { renderHook } from '@testing-library/react';
import {
  beginRequest,
  bindRequestContext,
  invalidateRequestScope,
  isRequestCurrent,
  resetRequestScopesForTests,
  useRequestScope,
} from './requestScope';

afterEach(() => {
  resetRequestScopesForTests();
});

describe('requestScope 集中式请求新鲜度', () => {
  it('同一 scope 连续请求仅最新 token 有效（乱序返回只应用最新结果）', () => {
    bindRequestContext('search-nav', 'f1|p1|ERROR');
    const first = beginRequest('search-nav');
    const second = beginRequest('search-nav');

    expect(isRequestCurrent(first)).toBe(false);
    expect(isRequestCurrent(second)).toBe(true);
    expect(first.context).toBe(second.context);
  });

  it('上下文变化会使在途请求立即过期', () => {
    bindRequestContext('bookmark-nav', 'f1|1');
    const token = beginRequest('bookmark-nav');
    expect(isRequestCurrent(token)).toBe(true);

    bindRequestContext('bookmark-nav', 'f2|1');
    expect(isRequestCurrent(token)).toBe(false);
  });

  it('取消 scope 使所有在途请求过期', () => {
    const token = beginRequest('workspace-restore', '/workspace');
    expect(isRequestCurrent(token)).toBe(true);

    invalidateRequestScope('workspace-restore');
    expect(isRequestCurrent(token)).toBe(false);
  });

  it('卸载时自动作废该 scope 的在途请求', () => {
    const { unmount } = renderHook(() => useRequestScope('bookmarks', 'A|0'));
    const token = beginRequest('bookmarks');
    expect(isRequestCurrent(token)).toBe(true);

    unmount();
    expect(isRequestCurrent(token)).toBe(false);
  });
});
