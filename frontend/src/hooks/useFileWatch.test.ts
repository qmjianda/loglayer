import { act, renderHook } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { useFileWatch, type FileWatchStatus } from './useFileWatch';

const bridgeMock = vi.hoisted(() => {
  const listeners: Array<(status: FileWatchStatus) => void> = [];
  return {
    listeners,
    checkFileWatch: vi.fn(),
    api: {
      fileWatchUpdated: {
        connect: vi.fn((listener: (status: FileWatchStatus) => void) => listeners.push(listener)),
        disconnect: vi.fn(),
      },
    },
  };
});

vi.mock('../bridge_client', () => ({
  initBridge: vi.fn(async () => bridgeMock.api),
  checkFileWatch: bridgeMock.checkFileWatch,
}));

const status = (overrides: Partial<FileWatchStatus> = {}): FileWatchStatus => ({
  fileId: 'f1',
  sessionId: 's1',
  revision: 1,
  sequence: 1,
  generation: 0,
  appendedTotal: 1,
  state: 'ready',
  change: 'append',
  rawLineCount: 2,
  lineCount: 2,
  matchCount: 0,
  displayLayout: {
    displayLen: 2,
    hiddenRunCount: 0,
    expandedRunCount: 0,
    layoutRevision: 0,
  },
  size: 20,
  ...overrides,
});

const watchResult = (value: FileWatchStatus) => ({ status: value });

const flush = async () => {
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
};

describe('useFileWatch', () => {
  beforeEach(() => {
    bridgeMock.listeners.length = 0;
    bridgeMock.api.fileWatchUpdated.connect.mockClear();
    bridgeMock.api.fileWatchUpdated.disconnect.mockClear();
    bridgeMock.checkFileWatch.mockReset();
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  it('轮询提交 ready 版本，并按 session/sequence 去重', async () => {
    bridgeMock.checkFileWatch.mockResolvedValue(watchResult(status()));
    const onCommit = vi.fn();
    const { result } = renderHook(() => useFileWatch(['f1'], onCommit));
    await flush();

    act(() => result.current.startWatching('f1'));
    await flush();

    expect(result.current.watched.f1).toBe(true);
    expect(result.current.statuses.f1.sequence).toBe(1);
    expect(onCommit).toHaveBeenCalledTimes(1);

    // 同一 session 的旧 sequence / 非轮询的新 session 均忽略
    act(() => bridgeMock.listeners[0](status({ sequence: 0, revision: 99 })));
    act(() => bridgeMock.listeners[0](status({ sessionId: 'other', revision: 5 })));
    expect(result.current.statuses.f1.sequence).toBe(1);
    expect(onCommit).toHaveBeenCalledTimes(1);

    act(() => bridgeMock.listeners[0](status({ sequence: 2, revision: 2 })));
    expect(result.current.statuses.f1.sequence).toBe(2);
    expect(onCommit).toHaveBeenCalledTimes(2);
  });

  it('轮询失败标记 unavailable，下一轮成功时自动对账', async () => {
    bridgeMock.checkFileWatch
      .mockRejectedValueOnce(new Error('offline'))
      .mockResolvedValueOnce(watchResult(status({ sequence: 2 })));
    const { result } = renderHook(() => useFileWatch(['f1'], vi.fn()));
    await flush();

    act(() => result.current.startWatching('f1'));
    await flush();
    expect(result.current.statuses.f1.state).toBe('unavailable');

    await act(async () => {
      await vi.advanceTimersByTimeAsync(1200);
    });
    await flush();
    expect(result.current.statuses.f1.state).toBe('ready');
    expect(result.current.statuses.f1.sequence).toBe(2);
  });

  it('停止监视后丢弃迟到响应', async () => {
    let resolveWatch: ((value: { status: FileWatchStatus }) => void) | undefined;
    bridgeMock.checkFileWatch.mockReturnValue(
      new Promise((resolve) => {
        resolveWatch = resolve;
      }),
    );
    const onCommit = vi.fn();
    const { result } = renderHook(() => useFileWatch(['f1'], onCommit));
    await flush();

    act(() => result.current.startWatching('f1'));
    await flush();
    act(() => result.current.stopWatching('f1'));

    await act(async () => {
      resolveWatch?.(watchResult(status()));
      await Promise.resolve();
      await Promise.resolve();
    });

    expect(onCommit).not.toHaveBeenCalled();
    expect(result.current.statuses.f1).toBeUndefined();
  });

  it('文件从 openIds 移除后停止轮询并清除状态', async () => {
    bridgeMock.checkFileWatch.mockResolvedValue(watchResult(status()));
    const { result, rerender } = renderHook(
      ({ ids }: { ids: string[] }) => useFileWatch(ids, vi.fn()),
      { initialProps: { ids: ['f1'] } },
    );
    await flush();
    act(() => result.current.startWatching('f1'));
    await flush();

    rerender({ ids: [] });
    await flush();
    expect(result.current.statuses.f1).toBeUndefined();
    const calls = bridgeMock.checkFileWatch.mock.calls.length;

    await act(async () => {
      await vi.advanceTimersByTimeAsync(1500);
    });
    expect(bridgeMock.checkFileWatch.mock.calls.length).toBe(calls);
  });
});
