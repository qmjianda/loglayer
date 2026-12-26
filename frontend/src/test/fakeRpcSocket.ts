import type {
  ClientMessage,
  RpcErrorCode,
  RpcResult,
  ServerMessage,
  TextInspectionDto,
} from '../generated/rpc';

/** 测试用可编程 WebSocket：记录发送帧并按 handler 自动回复类型化 RPC 帧。 */
export class FakeRpcSocket {
  static instances: FakeRpcSocket[] = [];
  static handler: ((socket: FakeRpcSocket, frame: ClientMessage) => void) | null = null;

  readyState = 0;
  onopen: ((event: unknown) => void) | null = null;
  onerror: ((event: unknown) => void) | null = null;
  onmessage: ((event: { data: unknown }) => void) | null = null;
  onclose: ((event: unknown) => void) | null = null;
  sent: ClientMessage[] = [];
  closed = false;

  constructor(public readonly url: string) {
    FakeRpcSocket.instances.push(this);
  }

  static reset(): void {
    FakeRpcSocket.instances = [];
    FakeRpcSocket.handler = null;
  }

  send(data: string): void {
    if (this.readyState !== 1) throw new Error('socket not open');
    const frame = JSON.parse(data) as ClientMessage;
    this.sent.push(frame);
    FakeRpcSocket.handler?.(this, frame);
  }

  close(): void {
    this.closed = true;
    this.readyState = 3;
  }

  open(): void {
    this.readyState = 1;
    this.onopen?.({});
  }

  drop(): void {
    this.readyState = 3;
    this.onclose?.({});
  }

  emit(message: ServerMessage): void {
    this.onmessage?.({ data: JSON.stringify(message) });
  }

  emitRaw(data: string): void {
    this.onmessage?.({ data });
  }

  respond(requestId: string, result: RpcResult, workspaceRevision = 1): void {
    this.emit({
      type: 'response',
      status: 'ok',
      requestId,
      workspaceRevision,
      result,
    });
  }

  respondError(
    requestId: string,
    code: RpcErrorCode,
    message = 'error',
    context: Record<string, string> = {},
    inspection?: TextInspectionDto,
  ): void {
    this.emit({
      type: 'response',
      status: 'err',
      requestId,
      error: { code, message, requestId, context, ...(inspection ? { inspection } : {}) },
    });
  }
}
