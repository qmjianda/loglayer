import { renderHook, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { DisplayLayout } from '../generated/rpc';
import type { FileBridgeAPI } from '../types';

vi.mock('../bridge_client', () => ({
  initBridge: vi.fn(),
}));

import { initBridge } from '../bridge_client';
import { useBridge } from './useBridge';

const mockInitBridge = vi.mocked(initBridge);

function makeSignal<T extends (...args: never[]) => void>() {
  let callback: T | null = null;
  return {
    connect: vi.fn((cb: T) => {
      callback = cb;
    }),
    disconnect: vi.fn(),
    emit: (...args: Parameters<T>) => callback?.(...args),
  };
}

beforeEach(() => {
  mockInitBridge.mockReset();
});

describe('useBridge', () => {
  it('pipelineFinished 信号转发可见数、匹配数与显示布局', async () => {
    const pipelineFinished =
      makeSignal<
        (fileId: string, newTotal: number, matchCount: number, layout?: DisplayLayout) => void
      >();
    const api = {
      ready: vi.fn().mockResolvedValue(undefined),
      fileLoaded: makeSignal(),
      pipelineFinished,
      statsFinished: makeSignal(),
      operationStarted: makeSignal(),
      operationProgress: makeSignal(),
      operationError: makeSignal(),
      pendingFilesCount: makeSignal(),
      workspaceOpened: makeSignal(),
      reconnected: makeSignal(),
      frontendReady: makeSignal(),
    } as unknown as FileBridgeAPI;
    mockInitBridge.mockResolvedValue(api);

    const onPipelineFinished = vi.fn();
    const { result, unmount } = renderHook(() => useBridge({ onPipelineFinished }));
    await waitFor(() => expect(result.current.bridgeReady).toBe(true));

    const layout: DisplayLayout = {
      displayLen: 6,
      hiddenRunCount: 2,
      expandedRunCount: 1,
      layoutRevision: 3,
    };
    pipelineFinished.emit('f1', 4, 2, layout);
    expect(onPipelineFinished).toHaveBeenCalledWith('f1', 4, 2, layout);

    unmount();
  });
});
