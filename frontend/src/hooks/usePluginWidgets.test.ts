import { afterEach, describe, expect, it, vi } from 'vitest';
import { act, renderHook, waitFor } from '@testing-library/react';
import { isKnownSlot, usePluginWidgets } from './usePluginWidgets';

describe('plugin widget slots', () => {
  it('accepts only fixed slots', () => {
    expect(isKnownSlot('sidebar')).toBe(true);
    expect(isKnownSlot('inspector')).toBe(true);
    expect(isKnownSlot('statusbar')).toBe(true);
    expect(isKnownSlot('editor_toolbar')).toBe(true);
    expect(isKnownSlot('floating-window')).toBe(false);
  });

  it('exposes the hook for declaration-only slot consumption', () => {
    expect(typeof usePluginWidgets).toBe('function');
  });
});

const widget = (overrides: Record<string, unknown> = {}) => ({
  type: 'W1',
  plugin_id: 'acme.p',
  display_name: '挂件',
  description: '',
  slot: 'statusbar',
  renderer_id: '',
  config: {},
  role: 'statusbar',
  refresh_interval: 0.05,
  ...overrides,
});

describe('usePluginWidgets 轮询健壮性', () => {
  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
  });

  it('间隔非有限数时不轮询（NaN/Infinity）', async () => {
    vi.useFakeTimers();
    for (const bad of [Number.NaN, Number.POSITIVE_INFINITY]) {
      const fetchMock = vi.fn((url: string) => {
        if (url.includes('get_ui_widgets')) {
          return Promise.resolve({
            ok: true,
            json: async () => [widget({ refresh_interval: bad })],
          });
        }
        return Promise.resolve({ ok: true, json: async () => ({ text: 'data' }) });
      });
      vi.stubGlobal('fetch', fetchMock);
      const { unmount } = renderHook(() => usePluginWidgets('statusbar'));
      await act(async () => {
        await vi.advanceTimersByTimeAsync(0);
      });
      await act(async () => {
        await vi.advanceTimersByTimeAsync(1000);
      });
      expect(fetchMock).toHaveBeenCalledTimes(1);
      unmount();
    }
  });

  it('慢请求乱序返回时保留最新请求结果', async () => {
    vi.useFakeTimers();
    const resolvers: Array<(data: unknown) => void> = [];
    const fetchMock = vi.fn((url: string) => {
      if (url.includes('get_ui_widgets')) {
        return Promise.resolve({ ok: true, json: async () => [widget()] });
      }
      return new Promise((resolve) => {
        resolvers.push((data) => resolve({ ok: true, json: async () => data }));
      });
    });
    vi.stubGlobal('fetch', fetchMock);
    const { result, unmount } = renderHook(() => usePluginWidgets('statusbar'));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(0);
    });
    expect(resolvers.length).toBe(1);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(50);
    });
    expect(resolvers.length).toBe(2);

    await act(async () => {
      resolvers[1]({ text: 'new' });
      await vi.advanceTimersByTimeAsync(0);
    });
    expect(result.current.widgetData.W1?.text).toBe('new');

    await act(async () => {
      resolvers[0]({ text: 'old' });
      await vi.advanceTimersByTimeAsync(0);
    });
    expect(result.current.widgetData.W1?.text).toBe('new');
    unmount();
  });
});
