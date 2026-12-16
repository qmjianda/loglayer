import { act, renderHook, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { FileBridgeAPI, LogLayer } from '../types';
import type { FileData } from './useFileManagement';
import { useSearchStore } from '../store/searchStore';
import { panelIdForFile } from '../utils';

const mockGetOpenFileIds = vi.fn();
const mockSyncAll = vi.fn();

vi.mock('../bridge_client', () => ({
  getOpenFileIds: (...args: unknown[]) => mockGetOpenFileIds(...args),
  syncAll: (...args: unknown[]) => mockSyncAll(...args),
}));

import { buildRecoverySearchPayload, useBackendRecovery } from './useBackendRecovery';

class FakeSignal {
  private callbacks = new Set<(...args: any[]) => void>();
  connect(cb: (...args: any[]) => void) {
    this.callbacks.add(cb);
  }
  disconnect(cb: (...args: any[]) => void) {
    this.callbacks.delete(cb);
  }
  emit(...args: any[]) {
    this.callbacks.forEach((cb) => cb(...args));
  }
}

const makeBridge = () => {
  const reconnected = new FakeSignal();
  const fileLoaded = new FakeSignal();
  return {
    reconnected,
    fileLoaded,
    api: { reconnected, fileLoaded } as unknown as FileBridgeAPI,
  };
};

const layer: LogLayer = {
  id: 'l1',
  name: 'ERROR 过滤',
  type: 'FILTER' as LogLayer['type'],
  enabled: true,
  config: { query: 'ERROR' },
};

const makeFile = (id: string, path: string, wasOpen = true): FileData => ({
  id,
  name: path.split('/').pop() || path,
  size: 10,
  lineCount: 2,
  rawCount: 2,
  layers: [layer],
  isBridged: true,
  path,
  wasOpen,
  history: { past: [], future: [] },
});

afterEach(() => {
  vi.clearAllMocks();
  useSearchStore.setState({ tabs: {}, activePanelId: null });
});

describe('useBackendRecovery 重连对账恢复', () => {
  it('只重开缺失的打开文件，fileLoaded 后按当前图层与搜索配置同步', async () => {
    const bridge = makeBridge();
    const panelId = panelIdForFile('/logs/a.log');
    useSearchStore.getState().ensureTab(panelId);
    useSearchStore.getState().setQuery(panelId, 'ERROR');
    useSearchStore.getState().setConfig(panelId, {
      regex: true,
      caseSensitive: true,
      wholeWord: true,
      mode: 'filter',
    });
    const a = makeFile('a', '/logs/a.log');
    const b = makeFile('b', '/logs/b.log');
    const closed = makeFile('closed', '/logs/closed.log', false);
    mockGetOpenFileIds.mockResolvedValue(['b']);
    const reopenFile = vi.fn().mockResolvedValue(true);

    const { rerender } = renderHook(
      ({ files }) => useBackendRecovery({ bridgeApi: bridge.api, files, reopenFile }),
      { initialProps: { files: [a, b, closed] } },
    );

    await act(async () => {
      bridge.reconnected.emit();
    });
    await waitFor(() => expect(reopenFile).toHaveBeenCalledWith('a', '/logs/a.log'));
    expect(reopenFile).toHaveBeenCalledTimes(1);
    expect(mockSyncAll).not.toHaveBeenCalled();

    // 保持恢复目标列表引用稳定，模拟 App 渲染最新状态
    rerender({ files: [a, b, closed] });
    act(() => {
      bridge.fileLoaded.emit('a');
    });

    expect(mockSyncAll).toHaveBeenCalledWith('a', [layer], {
      query: 'ERROR',
      regex: true,
      caseSensitive: true,
      wholeWord: true,
      mode: 'filter',
    });
  });

  it('后端会话仍存在时不重开且不重跑同步', async () => {
    const bridge = makeBridge();
    const a = makeFile('a', '/logs/a.log');
    mockGetOpenFileIds.mockResolvedValue(['a']);
    const reopenFile = vi.fn();

    renderHook(() => useBackendRecovery({ bridgeApi: bridge.api, files: [a], reopenFile }));
    await act(async () => {
      bridge.reconnected.emit();
    });

    expect(reopenFile).not.toHaveBeenCalled();
    expect(mockSyncAll).not.toHaveBeenCalled();
  });

  it('重开失败后可被下一次重连重试，查询失败则不动', async () => {
    const bridge = makeBridge();
    const a = makeFile('a', '/logs/a.log');
    mockGetOpenFileIds.mockResolvedValue([]);
    const reopenFile = vi.fn().mockResolvedValueOnce(false).mockResolvedValueOnce(true);

    renderHook(() => useBackendRecovery({ bridgeApi: bridge.api, files: [a], reopenFile }));

    await act(async () => {
      bridge.reconnected.emit();
    });
    await waitFor(() => expect(reopenFile).toHaveBeenCalledTimes(1));

    await act(async () => {
      bridge.reconnected.emit();
    });
    await waitFor(() => expect(reopenFile).toHaveBeenCalledTimes(2));

    mockGetOpenFileIds.mockResolvedValue(null);
    await act(async () => {
      bridge.reconnected.emit();
    });
    expect(reopenFile).toHaveBeenCalledTimes(2);
  });

  it('并发重连去重且卸载后不再响应信号', async () => {
    const bridge = makeBridge();
    const a = makeFile('a', '/logs/a.log');
    mockGetOpenFileIds.mockImplementation(
      () => new Promise((resolve) => setTimeout(() => resolve([]), 0)),
    );
    const reopenFile = vi.fn().mockResolvedValue(true);

    const { unmount } = renderHook(() =>
      useBackendRecovery({ bridgeApi: bridge.api, files: [a], reopenFile }),
    );

    await act(async () => {
      bridge.reconnected.emit();
      bridge.reconnected.emit();
    });
    await waitFor(() => expect(reopenFile).toHaveBeenCalledTimes(1));
    expect(mockGetOpenFileIds).toHaveBeenCalledTimes(1);

    unmount();
    await act(async () => {
      bridge.reconnected.emit();
    });
    expect(mockGetOpenFileIds).toHaveBeenCalledTimes(1);
    expect(reopenFile).toHaveBeenCalledTimes(1);
  });

  it('无 path / 无搜索页签返回 null，默认配置补齐 wholeWord/mode', () => {
    const noPath = { ...makeFile('x', '/logs/x.log'), path: undefined };
    expect(buildRecoverySearchPayload(noPath)).toBeNull();

    const plain = makeFile('p', '/logs/plain.log');
    expect(buildRecoverySearchPayload(plain)).toBeNull();

    const panelId = panelIdForFile(plain.path as string);
    useSearchStore.getState().ensureTab(panelId);
    useSearchStore.getState().setQuery(panelId, 'err');
    expect(buildRecoverySearchPayload(plain)).toEqual({
      query: 'err',
      regex: false,
      caseSensitive: false,
      wholeWord: false,
      mode: 'highlight',
    });
  });

  it('reopenFile 抛出异常时清理恢复标记并允许下次重试', async () => {
    const bridge = makeBridge();
    const a = makeFile('a', '/logs/a.log');
    mockGetOpenFileIds.mockResolvedValue([]);
    const reopenFile = vi.fn().mockRejectedValueOnce(new Error('network'));

    renderHook(() => useBackendRecovery({ bridgeApi: bridge.api, files: [a], reopenFile }));

    await act(async () => {
      bridge.reconnected.emit();
    });
    await waitFor(() => expect(reopenFile).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(mockGetOpenFileIds).toHaveBeenCalledTimes(1));

    await act(async () => {
      bridge.reconnected.emit();
    });
    await waitFor(() => expect(reopenFile).toHaveBeenCalledTimes(2));
  });
});
