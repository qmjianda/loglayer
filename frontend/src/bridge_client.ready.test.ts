import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ensureBridge, resetRpcClientForTests } from './bridge_client';
import { FakeRpcSocket } from './test/fakeRpcSocket';
import type { ClientMessage } from './generated/rpc';

function requestId(frame: ClientMessage): string | null {
  return frame.type === 'subscribe' || frame.type === 'request' ? frame.requestId : null;
}

describe('类型化 RPC ready 握手', () => {
  beforeEach(() => {
    FakeRpcSocket.reset();
    resetRpcClientForTests();
    vi.stubGlobal('WebSocket', FakeRpcSocket);
  });

  afterEach(() => {
    resetRpcClientForTests();
    vi.unstubAllGlobals();
  });

  it('等待 WebSocket open + 订阅快照后再发送 ready 命令', async () => {
    const order: string[] = [];
    FakeRpcSocket.handler = (socket, frame) => {
      const id = requestId(frame);
      if (!id) return;
      if (frame.type === 'subscribe') {
        order.push('subscribe');
        socket.respond(id, {
          kind: 'snapshot',
          snapshot: {
            workspaceRevision: 0,
            eventSequence: 0,
            principal: { kind: 'local', id: null, displayName: 'local' },
            workspace: null,
            openFiles: [],
            pendingCliFiles: 0,
          },
        });
      }
      if (frame.type === 'request' && frame.command.kind === 'ready') {
        order.push('ready');
        socket.respond(id, { kind: 'ack', ok: true });
      }
    };
    const api = await ensureBridge();
    if (!api) throw new Error('bridge init failed');
    const readyPromise = api.ready();
    await Promise.resolve();
    expect(FakeRpcSocket.instances).toHaveLength(1);
    expect(order).toEqual([]);

    FakeRpcSocket.instances[0].open();
    await readyPromise;
    expect(order).toEqual(['subscribe', 'ready']);
    const readyFrame = FakeRpcSocket.instances[0].sent[1];
    expect(readyFrame).toMatchObject({ type: 'request', command: { kind: 'ready' } });
  });
});
