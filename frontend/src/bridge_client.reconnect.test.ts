import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ensureBridge, resetRpcClientForTests } from './bridge_client';
import { useWorkspaceProjection } from './store/workspaceProjection';
import { FakeRpcSocket } from './test/fakeRpcSocket';
import type { ClientMessage, WorkspaceSnapshot } from './generated/rpc';

function snapshot(revision: number): WorkspaceSnapshot {
  return {
    workspaceRevision: revision,
    eventSequence: revision,
    principal: { kind: 'local', id: null, displayName: 'local' },
    workspace: null,
    openFiles: [],
    pendingCliFiles: 0,
  };
}

function requestId(frame: ClientMessage): string | null {
  return frame.type === 'subscribe' || frame.type === 'request' ? frame.requestId : null;
}

describe('类型化桥接重连快照', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    FakeRpcSocket.reset();
    resetRpcClientForTests();
    useWorkspaceProjection.getState().reset();
    vi.stubGlobal('WebSocket', FakeRpcSocket);
  });

  afterEach(() => {
    resetRpcClientForTests();
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it('首次连接不触发 reconnected；断线重连先重订阅快照再触发一次', async () => {
    let revision = 2;
    FakeRpcSocket.handler = (socket, frame) => {
      const id = requestId(frame);
      if (id && frame.type === 'subscribe') {
        socket.respond(id, { kind: 'snapshot', snapshot: snapshot(revision) });
      }
    };
    const api = await ensureBridge();
    if (!api) throw new Error('bridge init failed');
    const listener = vi.fn();
    api.reconnected.connect(listener);

    expect(FakeRpcSocket.instances).toHaveLength(1);
    FakeRpcSocket.instances[0].open();
    await vi.advanceTimersByTimeAsync(0);
    expect(listener).not.toHaveBeenCalled();
    expect(useWorkspaceProjection.getState().workspaceRevision).toBe(2);

    revision = 7;
    FakeRpcSocket.instances[0].drop();
    await vi.advanceTimersByTimeAsync(1000);
    expect(FakeRpcSocket.instances).toHaveLength(2);
    FakeRpcSocket.instances[1].open();
    await vi.advanceTimersByTimeAsync(0);
    expect(FakeRpcSocket.instances[1].sent[0]?.type).toBe('subscribe');
    expect(listener).toHaveBeenCalledTimes(1);
    expect(useWorkspaceProjection.getState().workspaceRevision).toBe(7);
  });
});
