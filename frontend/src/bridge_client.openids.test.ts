import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ensureBridge, getOpenFileIds, resetRpcClientForTests } from './bridge_client';
import { FakeRpcSocket } from './test/fakeRpcSocket';
import type { ClientMessage } from './generated/rpc';

function requestId(frame: ClientMessage): string | null {
  return frame.type === 'subscribe' || frame.type === 'request' ? frame.requestId : null;
}

describe('getOpenFileIds', () => {
  beforeEach(() => {
    FakeRpcSocket.reset();
    resetRpcClientForTests();
    vi.stubGlobal('WebSocket', FakeRpcSocket);
  });

  afterEach(() => {
    resetRpcClientForTests();
    vi.unstubAllGlobals();
  });

  it('经类型化 RPC 返回已打开文件列表；失败返回 null', async () => {
    FakeRpcSocket.handler = (socket, frame) => {
      const id = requestId(frame);
      if (!id) return;
      if (frame.type === 'subscribe') {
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
      } else if (frame.type === 'request' && frame.command.kind === 'list_open_files') {
        socket.respond(id, { kind: 'open_files', fileIds: ['a', 'b'] });
      }
    };
    const api = await ensureBridge();
    if (!api) throw new Error('bridge init failed');
    FakeRpcSocket.instances[0].open();
    await expect(getOpenFileIds()).resolves.toEqual(['a', 'b']);

    FakeRpcSocket.handler = (socket, frame) => {
      const id = requestId(frame);
      if (id && frame.type === 'request') socket.respondError(id, 'unavailable', 'offline');
    };
    await expect(getOpenFileIds()).resolves.toBeNull();
  });
});
