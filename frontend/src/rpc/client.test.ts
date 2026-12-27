import { afterEach, describe, expect, it, vi } from 'vitest';
import type { ClientMessage, RpcEvent, RpcResult, ServerMessage } from '../generated/rpc';
import { RpcClient, RpcClientError, type WebSocketLike } from './client';

class FakeSocket implements WebSocketLike {
  readyState = 0;
  onopen: ((event: unknown) => void) | null = null;
  onerror: ((event: unknown) => void) | null = null;
  onmessage: ((event: { data: unknown }) => void) | null = null;
  onclose: ((event: unknown) => void) | null = null;
  sent: ClientMessage[] = [];
  closed = false;

  constructor(public readonly url: string) {}

  send(data: string): void {
    if (this.readyState !== 1) throw new Error('socket not open');
    this.sent.push(JSON.parse(data) as ClientMessage);
  }

  close(): void {
    this.closed = true;
    if (this.readyState !== 3) {
      this.readyState = 3;
    }
  }

  open(): void {
    this.readyState = 1;
    this.onopen?.({});
  }

  drop(): void {
    this.readyState = 3;
    this.onclose?.({});
  }

  emitMessage(message: ServerMessage): void {
    this.onmessage?.({ data: JSON.stringify(message) });
  }

  emitRaw(data: string): void {
    this.onmessage?.({ data });
  }
}

async function waitForSent(socket: FakeSocket, count = 1): Promise<void> {
  for (let i = 0; i < 30 && socket.sent.length < count; i += 1) {
    await Promise.resolve();
  }
  expect(socket.sent.length).toBeGreaterThanOrEqual(count);
}

function makeClient() {
  const sockets: FakeSocket[] = [];
  const client = new RpcClient({
    url: 'ws://test.invalid/rpc',
    webSocketFactory: (url) => {
      const socket = new FakeSocket(url);
      sockets.push(socket);
      return socket;
    },
    reconnect: true,
    reconnectBaseDelayMs: 10,
    maxReconnectAttempts: 3,
    connectionTimeoutMs: 1000,
  });
  return { client, sockets };
}

function okResponse(requestId: string, result: RpcResult, revision = 1): ServerMessage {
  return {
    type: 'response',
    status: 'ok',
    requestId,
    workspaceRevision: revision,
    result,
  };
}

function errResponse(
  requestId: string,
  code: 'invalid_input' | 'cancelled' | 'stale' | 'conflict' | 'not_found',
  message: string,
  context: Record<string, string> = {},
): ServerMessage {
  return {
    type: 'response',
    status: 'err',
    requestId,
    error: { code, message, requestId, context },
  };
}

function snapshot(requestId: string, sequence: number): ServerMessage {
  return okResponse(requestId, {
    kind: 'snapshot',
    snapshot: {
      workspaceRevision: 2,
      eventSequence: sequence,
      principal: { kind: 'local', id: null, displayName: 'local' },
      workspace: null,
      openFiles: [],
      pendingCliFiles: 0,
    },
  });
}

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

describe('RpcClient 类型化传输', () => {
  it('连接后订阅并返回类型化快照，消息为结构化载荷', async () => {
    const { client, sockets } = makeClient();
    const subscribePromise = client.subscribe();
    expect(sockets).toHaveLength(1);
    sockets[0].open();
    await waitForSent(sockets[0]);
    const subFrame = sockets[0].sent[0];
    expect(subFrame.type).toBe('subscribe');
    if (subFrame.type !== 'subscribe') throw new Error('expected subscribe');
    expect(subFrame.requestId).toBe('rpc-1');

    sockets[0].emitMessage(snapshot(subFrame.requestId, 5));
    const result = await subscribePromise;
    expect(result.workspaceRevision).toBe(2);
    expect(result.eventSequence).toBe(5);
    expect(result.principal.kind).toBe('local');

    const call = client.call({ kind: 'ping' });
    const requestFrame = sockets[0].sent[1];
    expect(requestFrame.type).toBe('request');
    if (requestFrame.type !== 'request') throw new Error('expected request');
    expect(requestFrame.command).toEqual({ kind: 'ping' });
    sockets[0].emitMessage(
      okResponse(requestFrame.requestId, { kind: 'pong', version: '0.4.0', protocolVersion: 1 }),
    );
    await expect(call).resolves.toEqual({ kind: 'pong', version: '0.4.0', protocolVersion: 1 });
  });

  it('连接中断时在途请求以 connection_lost 拒绝并携带请求/方法上下文', async () => {
    const { client, sockets } = makeClient();
    const callPromise = client.call({
      kind: 'open_file',
      fileId: 'f1',
      path: '/tmp/a.log',
      encoding: null,
    });
    sockets[0].open();
    await waitForSent(sockets[0]);
    const sent = sockets[0].sent[0];
    if (sent.type !== 'request') throw new Error('expected request');
    sockets[0].drop();
    await expect(callPromise).rejects.toMatchObject({
      name: 'RpcClientError',
      kind: 'connection_lost',
      requestId: sent.requestId,
      method: 'open_file',
      isConnectionLost: true,
    });
    await expect(callPromise).rejects.toBeInstanceOf(RpcClientError);
  });

  it('损坏帧/形状错误返回 protocol_error 且保留方法与请求上下文', async () => {
    const { client, sockets } = makeClient();
    const protocolErrors: RpcClientError[] = [];
    client.onProtocolError((error) => protocolErrors.push(error));
    const callPromise = client.call({
      kind: 'read_visible_lines',
      fileId: 'f1',
      startLine: 0,
      count: 10,
      sessionId: null,
      revision: null,
    });
    sockets[0].open();
    await waitForSent(sockets[0]);
    const sent = sockets[0].sent[0];
    if (sent.type !== 'request') throw new Error('expected request');

    // JSON 解析失败：在途请求全部以协议错误失败
    sockets[0].emitRaw('{not-json');
    await expect(callPromise).rejects.toMatchObject({
      kind: 'protocol_error',
      requestId: sent.requestId,
      method: 'read_visible_lines',
      isProtocolError: true,
    });
    expect(protocolErrors).toHaveLength(1);
    expect(protocolErrors[0].method).toBe('read_visible_lines');
  });

  it('响应缺少结构化结果时对指定请求返回 protocol_error', async () => {
    const { client, sockets } = makeClient();
    const callPromise = client.call({ kind: 'ping' });
    sockets[0].open();
    await waitForSent(sockets[0]);
    const sent = sockets[0].sent[0];
    if (sent.type !== 'request') throw new Error('expected request');
    sockets[0].emitMessage({
      type: 'response',
      status: 'ok',
      requestId: sent.requestId,
      workspaceRevision: 1,
    } as unknown as ServerMessage);
    await expect(callPromise).rejects.toMatchObject({
      kind: 'protocol_error',
      requestId: sent.requestId,
      method: 'ping',
    });
  });

  it('区分服务端业务错误、过期与取消', async () => {
    const { client, sockets } = makeClient();
    const invalid = client.call({ kind: 'ping' });
    sockets[0].open();
    await waitForSent(sockets[0]);
    let sent = sockets[0].sent[0];
    if (sent.type !== 'request') throw new Error('expected request');
    sockets[0].emitMessage(
      errResponse(sent.requestId, 'invalid_input', 'bad layer', { layerId: 'L1' }),
    );
    await expect(invalid).rejects.toMatchObject({
      kind: 'server_error',
      code: 'invalid_input',
      requestId: sent.requestId,
      method: 'ping',
      context: { layerId: 'L1' },
      isServerError: true,
    });

    const stale = client.call({ kind: 'ping' });
    await waitForSent(sockets[0], 2);
    sent = sockets[0].sent[1];
    if (sent.type !== 'request') throw new Error('expected request');
    sockets[0].emitMessage(errResponse(sent.requestId, 'stale', 'old view'));
    const staleError = await stale.catch((error) => error as RpcClientError);
    expect(staleError.kind).toBe('stale');
    expect(staleError.isStale).toBe(true);
    expect(staleError.isSilent).toBe(true);
  });

  it('取消通过 cancel 帧送达并本地拒绝 cancelled；迟到响应被丢弃', async () => {
    const { client, sockets } = makeClient();
    const events: RpcEvent[] = [];
    client.onEvent((event) => events.push(event));
    const controller = new AbortController();
    const callPromise = client.call({ kind: 'ping' }, { signal: controller.signal });
    sockets[0].open();
    await waitForSent(sockets[0]);
    const sent = sockets[0].sent[0];
    if (sent.type !== 'request') throw new Error('expected request');
    controller.abort();
    await expect(callPromise).rejects.toMatchObject({
      kind: 'cancelled',
      requestId: sent.requestId,
      method: 'ping',
      isCancelled: true,
      isSilent: true,
    });
    const cancelFrame = sockets[0].sent[1];
    expect(cancelFrame).toEqual({ type: 'cancel', requestId: sent.requestId });

    // 迟到响应被忽略且不抛异常
    sockets[0].emitMessage(
      okResponse(sent.requestId, { kind: 'pong', version: 'x', protocolVersion: 1 }),
    );
    // 过期/取消错误分类
    const cancelled = client.call({ kind: 'ping' });
    await waitForSent(sockets[0], 3);
    const sent2 = sockets[0].sent[2];
    if (sent2.type !== 'request') throw new Error('expected request');
    sockets[0].emitMessage(errResponse(sent2.requestId, 'cancelled', 'superseded'));
    await expect(cancelled).rejects.toMatchObject({
      kind: 'cancelled',
      isSilent: true,
      code: 'cancelled',
    });
    // 事件监听保持工作
    const event: RpcEvent = {
      sequence: 1,
      workspaceRevision: 1,
      event: { kind: 'operationStarted', fileId: 'f1', operation: 'filtering' },
    };
    sockets[0].emitMessage({ type: 'event', ...event });
    expect(events).toEqual([event]);
  });

  it('断线自动重连后通知 reconnected 并可继续请求', async () => {
    vi.useFakeTimers();
    const { client, sockets } = makeClient();
    const states: string[] = [];
    const reconnected = vi.fn();
    client.onConnectionState((state) => states.push(state));
    client.onReconnected(reconnected);

    const first = client.subscribe();
    sockets[0].open();
    await waitForSent(sockets[0]);
    const subSent = sockets[0].sent[0];
    if (subSent.type !== 'subscribe') throw new Error('expected subscribe');
    sockets[0].emitMessage(snapshot(subSent.requestId, 1));
    await first;
    expect(reconnected).not.toHaveBeenCalled();

    sockets[0].drop();
    expect(states).toContain('reconnecting');
    await vi.advanceTimersByTimeAsync(10);
    expect(sockets).toHaveLength(2);
    sockets[1].open();
    expect(reconnected).toHaveBeenCalledTimes(1);
    expect(states[states.length - 1]).toBe('connected');

    const call = client.call({ kind: 'ping' });
    const sent = sockets[1].sent[0];
    if (sent.type !== 'request') throw new Error('expected request');
    sockets[1].emitMessage(
      okResponse(sent.requestId, { kind: 'pong', version: '0.4.0', protocolVersion: 1 }),
    );
    await expect(call).resolves.toMatchObject({ kind: 'pong' });
  });

  it('建连等待期间 abort 立即取消请求且建连后不发送请求帧', async () => {
    const { client, sockets } = makeClient();
    const controller = new AbortController();
    const call = client.call({ kind: 'ping' }, { signal: controller.signal });
    const outcome = call.then(
      () => null,
      (error: unknown) => error,
    );
    expect(sockets).toHaveLength(1);
    controller.abort();
    sockets[0].open();
    const settled = await Promise.race([
      outcome,
      new Promise<string>((resolve) => setTimeout(() => resolve('timeout'), 30)),
    ]);
    expect(settled).toMatchObject({ kind: 'cancelled' });
    expect(sockets[0].sent).toHaveLength(0);
  });

  it('建连超时后拒绝请求并继续自动重连而非卡在 connecting', async () => {
    vi.useFakeTimers();
    const { client, sockets } = makeClient();
    const states: string[] = [];
    client.onConnectionState((state) => states.push(state));

    const call = client.call({ kind: 'ping' });
    const outcome = call.then(
      () => null,
      (error: unknown) => error,
    );
    expect(sockets).toHaveLength(1);
    expect(client.state).toBe('connecting');
    await vi.advanceTimersByTimeAsync(1000);
    const error = await outcome;
    expect(error).toMatchObject({
      kind: 'connection_lost',
      message: 'WebSocket connection timed out',
    });
    expect(sockets[0].closed).toBe(true);
    expect(client.state).toBe('reconnecting');
    expect(states).toContain('reconnecting');

    await vi.advanceTimersByTimeAsync(10);
    expect(sockets).toHaveLength(2);
    sockets[1].open();
    expect(client.state).toBe('connected');

    // 已连接后的重连尝试再次超时，也必须继续下一次自动重连。
    sockets[1].drop();
    expect(client.state).toBe('reconnecting');
    await vi.advanceTimersByTimeAsync(10);
    expect(sockets).toHaveLength(3);
    await vi.advanceTimersByTimeAsync(1000);
    expect(client.state).toBe('reconnecting');
    await vi.advanceTimersByTimeAsync(20);
    expect(sockets).toHaveLength(4);
  });

  it('未连接且禁用自动连接时返回连接中断错误而非空结果', async () => {
    const sockets: FakeSocket[] = [];
    const client = new RpcClient({
      url: 'ws://test.invalid/rpc',
      autoConnect: false,
      webSocketFactory: (url) => {
        const socket = new FakeSocket(url);
        sockets.push(socket);
        return socket;
      },
    });
    await expect(client.call({ kind: 'ping' })).rejects.toMatchObject({
      kind: 'connection_lost',
      method: 'ping',
    });
    expect(sockets).toHaveLength(0);
  });
});
