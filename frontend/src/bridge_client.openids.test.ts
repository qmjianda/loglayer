import { describe, expect, it, vi } from 'vitest';

describe('getOpenFileIds 未初始化桥接', () => {
  it('返回 null 而不抛错', async () => {
    const module = await import('./bridge_client');
    await expect(module.getOpenFileIds()).resolves.toBeNull();
    vi.restoreAllMocks();
  });
});
