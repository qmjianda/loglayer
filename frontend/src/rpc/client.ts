/**
 * 类型化 RPC 客户端（单一 WebSocket 传输）。
 *
 * 与 `loglayer-protocol` 生成的 TS 类型一一对应；明确区分：
 * - 连接中断（connection_lost）
 * - 协议帧/解析错误（protocol_error）
 * - 服务端业务错误（server_error，带稳定 code/context）
 * - 取消（cancelled）与过期（stale）
 */

import type {
  ClientMessage,
  RpcCommand,
  RpcError,
  RpcErrorCode,
  RpcEvent,
  RpcEventKind,
  RpcRequest,
  RpcResult,
  ServerMessage,
  TextInspectionDto,
  WorkspaceSnapshot,
} from '../generated/rpc';

export type RpcConnectionState = 'disconnected' | 'connecting' | 'connected' | 'reconnecting';

export type RpcClientErrorKind =
  'connection_lost' | 'protocol_error' | 'server_error' | 'cancelled' | 'stale';

export interface RpcClientErrorDetails {
  code?: RpcErrorCode;
  requestId?: string;
  method?: string;
  context?: Record<string, string>;
  inspection?: TextInspectionDto;
  cause?: unknown;
}

export class RpcClientError extends Error {
  readonly kind: RpcClientErrorKind;
  readonly code?: RpcErrorCode;
  readonly requestId?: string;
  readonly method?: string;
  readonly context?: Record<string, string>;
  readonly inspection?: TextInspectionDto;

  constructor(kind: RpcClientErrorKind, message: string, details: RpcClientErrorDetails = {}) {
    super(message);
    this.name = 'RpcClientError';
    this.kind = kind;
    this.code = details.code;
    this.requestId = details.requestId;
    this.method = details.method;
    this.context = details.context;
    this.inspection = details.inspection;
    Object.setPrototypeOf(this, new.target.prototype);
  }

  get isConnectionLost(): boolean {
    return this.kind === 'connection_lost';
  }

  get isProtocolError(): boolean {
    return this.kind === 'protocol_error';
  }

  get isServerError(): boolean {
    return this.kind === 'server_error';
  }

  get isCancelled(): boolean {
    return this.kind === 'cancelled';
  }

  get isStale(): boolean {
    return this.kind === 'stale';
  }

  /** 取消/过期不应作为普通错误提示用户。 */
  get isSilent(): boolean {
    return this.kind === 'cancelled' || this.kind === 'stale';
  }
}

export interface WebSocketLike {
  readonly readyState: number;
  onopen: ((event: unknown) => void) | null;
  onerror: ((event: unknown) => void) | null;
  onmessage: ((event: { data: unknown }) => void) | null;
  onclose: ((event: unknown) => void) | null;
  send(data: string): void;
  close(): void;
}

export interface RpcCallOptions {
  expectedRevision?: number;
  signal?: AbortSignal;
}

export interface RpcClientOptions {
  url: string;
  webSocketFactory?: (url: string) => WebSocketLike;
  /** 首次调用/订阅时自动建连，默认 true。 */
  autoConnect?: boolean;
  /** 断线后自动重连，默认 true。 */
  reconnect?: boolean;
  reconnectBaseDelayMs?: number;
  maxReconnectAttempts?: number;
  /** 建连超时（毫秒），默认 10000。 */
  connectionTimeoutMs?: number;
}

type EventListener = (event: RpcEvent) => void;
type ConnectionListener = (state: RpcConnectionState) => void;
type ReconnectedListener = () => void;
type ProtocolErrorListener = (error: RpcClientError) => void;
type Unsubscribe = () => void;

interface PendingRequest {
  method: string;
  resolve: (result: RpcResult) => void;
  reject: (error: RpcClientError) => void;
  cleanup: () => void;
}

const WS_OPEN = 1;
const RPC_ERROR_CODES: ReadonlySet<string> = new Set([
  'invalid_input',
  'not_found',
  'unavailable',
  'cancelled',
  'stale',
  'conflict',
  'unauthorized',
  'internal',
  'invalid_text_file',
  'encoding_mismatch',
  'binary_file',
]);

function isRecord(value: unknown): value is Record<string, unknown> {
  return !!value && typeof value === 'object' && !Array.isArray(value);
}

function isValidRpcError(value: unknown): value is RpcError {
  if (!isRecord(value)) return false;
  if (typeof value.code !== 'string' || !RPC_ERROR_CODES.has(value.code)) return false;
  if (typeof value.message !== 'string') return false;
  if (
    value.requestId !== undefined &&
    value.requestId !== null &&
    typeof value.requestId !== 'string'
  ) {
    return false;
  }
  if (value.context !== undefined) {
    if (!isRecord(value.context)) return false;
    for (const v of Object.values(value.context)) {
      if (typeof v !== 'string') return false;
    }
  }
  return true;
}

function classifyServerError(error: RpcError, requestId?: string, method?: string): RpcClientError {
  const details: RpcClientErrorDetails = {
    code: error.code,
    requestId: error.requestId ?? requestId,
    method,
    context: error.context,
    inspection: error.inspection ?? undefined,
  };
  if (error.code === 'cancelled') {
    return new RpcClientError('cancelled', error.message, details);
  }
  if (error.code === 'stale' || error.code === 'conflict') {
    return new RpcClientError('stale', error.message, details);
  }
  return new RpcClientError('server_error', error.message, details);
}

type ParseResult =
  { ok: true; message: ServerMessage } | { ok: false; error: string; requestId?: string };

function parseServerMessage(raw: string): ParseResult {
  let value: unknown;
  try {
    value = JSON.parse(raw);
  } catch (error) {
    return { ok: false, error: `invalid JSON: ${String(error)}` };
  }
  if (!isRecord(value) || typeof value.type !== 'string') {
    return { ok: false, error: 'missing message type' };
  }
  if (value.type === 'response') {
    const requestId = typeof value.requestId === 'string' ? value.requestId : undefined;
    if (value.status === 'ok') {
      if (typeof value.requestId !== 'string') {
        return { ok: false, error: 'response missing requestId' };
      }
      if (typeof value.workspaceRevision !== 'number') {
        return { ok: false, error: 'response missing workspaceRevision', requestId };
      }
      if (!isRecord(value.result) || typeof value.result.kind !== 'string') {
        return { ok: false, error: 'response missing typed result', requestId };
      }
      return { ok: true, message: value as unknown as ServerMessage };
    }
    if (value.status === 'err') {
      if (typeof value.requestId !== 'string') {
        return { ok: false, error: 'error response missing requestId' };
      }
      if (!isValidRpcError(value.error)) {
        return { ok: false, error: 'error response missing structured error', requestId };
      }
      return { ok: true, message: value as unknown as ServerMessage };
    }
    return { ok: false, error: `unknown response status: ${String(value.status)}`, requestId };
  }
  if (value.type === 'event') {
    if (typeof value.sequence !== 'number' || typeof value.workspaceRevision !== 'number') {
      return { ok: false, error: 'event missing sequence/revision' };
    }
    if (!isRecord(value.event) || typeof value.event.kind !== 'string') {
      return { ok: false, error: 'event missing typed kind' };
    }
    return { ok: true, message: value as unknown as ServerMessage };
  }
  return { ok: false, error: `unknown message type: ${value.type}` };
}

export class RpcClient {
  private readonly options: Required<
    Pick<
      RpcClientOptions,
      | 'autoConnect'
      | 'reconnect'
      | 'reconnectBaseDelayMs'
      | 'maxReconnectAttempts'
      | 'connectionTimeoutMs'
    >
  > &
    RpcClientOptions;
  private ws: WebSocketLike | null = null;
  private connectionState: RpcConnectionState = 'disconnected';
  private connectPromise: Promise<void> | null = null;
  private reconnectTimer: ReturnType<typeof setTimeout> | null = null;
  private reconnectAttempts = 0;
  private everConnected = false;
  private manualClose = false;
  private requestCounter = 0;
  private readonly pending = new Map<string, PendingRequest>();
  private readonly eventListeners = new Set<EventListener>();
  private readonly connectionListeners = new Set<ConnectionListener>();
  private readonly reconnectedListeners = new Set<ReconnectedListener>();
  private readonly protocolErrorListeners = new Set<ProtocolErrorListener>();

  constructor(options: RpcClientOptions) {
    this.options = {
      autoConnect: true,
      reconnect: true,
      reconnectBaseDelayMs: 1000,
      maxReconnectAttempts: 10,
      connectionTimeoutMs: 10000,
      ...options,
    };
  }

  get state(): RpcConnectionState {
    return this.connectionState;
  }

  onEvent(listener: EventListener): Unsubscribe {
    this.eventListeners.add(listener);
    return () => this.eventListeners.delete(listener);
  }

  onConnectionState(listener: ConnectionListener): Unsubscribe {
    this.connectionListeners.add(listener);
    return () => this.connectionListeners.delete(listener);
  }

  onReconnected(listener: ReconnectedListener): Unsubscribe {
    this.reconnectedListeners.add(listener);
    return () => this.reconnectedListeners.delete(listener);
  }

  onProtocolError(listener: ProtocolErrorListener): Unsubscribe {
    this.protocolErrorListeners.add(listener);
    return () => this.protocolErrorListeners.delete(listener);
  }

  async connect(): Promise<void> {
    if (this.ws && this.connectionState === 'connected') return;
    if (this.connectPromise) return this.connectPromise;
    this.manualClose = false;
    if (this.reconnectTimer) {
      clearTimeout(this.reconnectTimer);
      this.reconnectTimer = null;
    }
    this.connectPromise = this.openSocket();
    try {
      await this.connectPromise;
    } finally {
      this.connectPromise = null;
    }
  }

  private setState(state: RpcConnectionState): void {
    if (this.connectionState === state) return;
    this.connectionState = state;
    for (const listener of this.connectionListeners) listener(state);
  }

  private createSocket(): WebSocketLike {
    if (this.options.webSocketFactory) {
      return this.options.webSocketFactory(this.options.url);
    }
    return new WebSocket(this.options.url) as unknown as WebSocketLike;
  }

  private openSocket(): Promise<void> {
    return new Promise<void>((resolve, reject) => {
      this.setState(this.everConnected ? 'reconnecting' : 'connecting');
      let settled = false;
      let socket: WebSocketLike;
      try {
        socket = this.createSocket();
      } catch (error) {
        this.setState('disconnected');
        reject(
          new RpcClientError('connection_lost', `failed to create WebSocket: ${String(error)}`, {
            cause: error,
          }),
        );
        return;
      }
      this.ws = socket;
      let timer: ReturnType<typeof setTimeout> | null = null;
      const finishOpen = () => {
        if (settled) return;
        settled = true;
        if (timer) clearTimeout(timer);
        resolve();
      };
      const failOpen = (error: RpcClientError) => {
        if (settled) return;
        settled = true;
        if (timer) clearTimeout(timer);
        reject(error);
      };
      timer = setTimeout(() => {
        const error = new RpcClientError('connection_lost', 'WebSocket connection timed out', {
          method: 'connect',
        });
        failOpen(error);
        this.teardownSocket(socket);
        this.rejectAllPending(error);
        if (this.manualClose) {
          this.setState('disconnected');
          return;
        }
        // 与 onclose 一致：超时也是连接丢失，必须继续自动重连，不能停在 connecting/reconnecting。
        this.scheduleReconnect();
      }, this.options.connectionTimeoutMs);

      socket.onopen = () => {
        if (this.ws !== socket) return;
        const isReconnect = this.everConnected;
        this.everConnected = true;
        this.reconnectAttempts = 0;
        this.setState('connected');
        finishOpen();
        if (isReconnect) {
          for (const listener of this.reconnectedListeners) listener();
        }
      };
      socket.onerror = () => {
        // 具体错误通过 onclose/连接丢失统一分类；不泄漏底层异常。
      };
      socket.onmessage = (event) => {
        if (this.ws !== socket) return;
        if (typeof event.data !== 'string') {
          this.handleProtocolFailure('non-text protocol frame', undefined);
          return;
        }
        this.handleRawMessage(event.data);
      };
      socket.onclose = () => {
        if (this.ws !== socket) return;
        this.ws = null;
        const loss = new RpcClientError('connection_lost', 'WebSocket connection closed', {
          method: 'connection',
        });
        // 先让建连等待失败，再拒绝在途请求。
        if (!settled) {
          failOpen(loss);
        }
        this.rejectAllPending(loss);
        if (this.manualClose) {
          this.setState('disconnected');
          return;
        }
        this.scheduleReconnect();
      };
    });
  }

  private teardownSocket(socket: WebSocketLike): void {
    // 先摘除当前 socket 再 close，避免 close 同步触发 onclose 时重复调度重连。
    if (this.ws === socket) {
      this.ws = null;
    }
    try {
      socket.close();
    } catch {
      // ignore close errors
    }
  }

  private scheduleReconnect(): void {
    if (!this.options.reconnect) {
      this.setState('disconnected');
      return;
    }
    if (this.reconnectAttempts >= this.options.maxReconnectAttempts) {
      this.setState('disconnected');
      return;
    }
    this.reconnectAttempts += 1;
    const delay = this.options.reconnectBaseDelayMs * Math.pow(2, this.reconnectAttempts - 1);
    this.setState('reconnecting');
    this.reconnectTimer = setTimeout(() => {
      this.reconnectTimer = null;
      void this.connect().catch(() => {
        // 连接失败由 onclose 再次调度；若创建失败则主动继续。
        if (!this.ws && this.connectionState === 'disconnected' && !this.manualClose) {
          this.scheduleReconnect();
        }
      });
    }, delay);
  }

  close(): void {
    this.manualClose = true;
    if (this.reconnectTimer) {
      clearTimeout(this.reconnectTimer);
      this.reconnectTimer = null;
    }
    const socket = this.ws;
    this.ws = null;
    if (socket) this.teardownSocket(socket);
    this.rejectAllPending(
      new RpcClientError('connection_lost', 'RPC client closed', { method: 'connection' }),
    );
    this.setState('disconnected');
  }

  private rejectAllPending(error: RpcClientError): void {
    for (const [requestId, pending] of Array.from(this.pending.entries())) {
      this.pending.delete(requestId);
      pending.cleanup();
      pending.reject(
        new RpcClientError(error.kind, error.message, {
          code: error.code,
          requestId,
          method: pending.method,
          context: error.context,
          cause: error,
        }),
      );
    }
  }

  private nextRequestId(): string {
    this.requestCounter += 1;
    return `rpc-${this.requestCounter}`;
  }

  private sendFrame(message: ClientMessage): boolean {
    const socket = this.ws;
    if (!socket || socket.readyState !== WS_OPEN) return false;
    try {
      socket.send(JSON.stringify(message));
      return true;
    } catch {
      return false;
    }
  }

  private async awaitConnection(signal: AbortSignal | undefined, method: string): Promise<void> {
    if (signal?.aborted) {
      throw new RpcClientError('cancelled', 'request cancelled', { method });
    }
    const connection = this.connect();
    if (!signal) {
      await connection;
      return;
    }
    await new Promise<void>((resolve, reject) => {
      const onAbort = () => {
        signal.removeEventListener('abort', onAbort);
        reject(new RpcClientError('cancelled', 'request cancelled', { method }));
      };
      signal.addEventListener('abort', onAbort, { once: true });
      connection.then(
        () => {
          signal.removeEventListener('abort', onAbort);
          if (signal.aborted) {
            reject(new RpcClientError('cancelled', 'request cancelled', { method }));
          } else {
            resolve();
          }
        },
        (error) => {
          signal.removeEventListener('abort', onAbort);
          reject(error);
        },
      );
    });
  }

  async call(command: RpcCommand, options: RpcCallOptions = {}): Promise<RpcResult> {
    const method = command.kind;
    if (options.signal?.aborted) {
      throw new RpcClientError('cancelled', 'request aborted', { method });
    }
    if (this.connectionState !== 'connected') {
      if (!this.options.autoConnect) {
        throw new RpcClientError('connection_lost', 'RPC client is not connected', { method });
      }
      try {
        await this.awaitConnection(options.signal, method);
      } catch (error) {
        if (error instanceof RpcClientError && error.kind === 'cancelled') {
          throw error;
        }
        if (error instanceof RpcClientError) {
          throw new RpcClientError('connection_lost', error.message, {
            method,
            requestId: error.requestId,
            cause: error,
          });
        }
        throw new RpcClientError('connection_lost', 'failed to connect', { method, cause: error });
      }
      // 建连完成与发送之间若已 abort，不得再发出过期请求帧。
      if (options.signal?.aborted) {
        throw new RpcClientError('cancelled', 'request cancelled', { method });
      }
    }
    const requestId = this.nextRequestId();
    return new Promise<RpcResult>((resolve, reject) => {
      const onAbort = () => {
        const pending = this.pending.get(requestId);
        if (!pending) return;
        this.pending.delete(requestId);
        pending.cleanup();
        this.sendFrame({ type: 'cancel', requestId });
        reject(
          new RpcClientError('cancelled', 'request cancelled', {
            requestId,
            method,
          }),
        );
      };
      const cleanup = () => {
        options.signal?.removeEventListener('abort', onAbort);
      };
      options.signal?.addEventListener('abort', onAbort, { once: true });
      this.pending.set(requestId, {
        method,
        resolve: (result) => {
          cleanup();
          resolve(result);
        },
        reject: (error) => {
          cleanup();
          reject(error);
        },
        cleanup,
      });
      const request: RpcRequest = {
        requestId,
        expectedRevision: options.expectedRevision ?? null,
        command,
      };
      const frame: ClientMessage = { type: 'request', ...request };
      if (!this.sendFrame(frame)) {
        this.pending.delete(requestId);
        cleanup();
        reject(
          new RpcClientError('connection_lost', 'failed to send RPC request', {
            requestId,
            method,
          }),
        );
      }
    });
  }

  async subscribe(
    options: {
      fileIds?: string[];
      sinceSequence?: number;
    } = {},
  ): Promise<WorkspaceSnapshot> {
    if (this.connectionState !== 'connected') {
      await this.connect();
    }
    const requestId = this.nextRequestId();
    return new Promise<WorkspaceSnapshot>((resolve, reject) => {
      const cleanup = () => {};
      this.pending.set(requestId, {
        method: 'subscribe',
        resolve: (result) => {
          cleanup();
          if (result.kind !== 'snapshot') {
            reject(
              new RpcClientError(
                'protocol_error',
                `subscribe expected snapshot result, got ${result.kind}`,
                { requestId, method: 'subscribe' },
              ),
            );
            return;
          }
          resolve(result.snapshot);
        },
        reject: (error) => {
          cleanup();
          reject(error);
        },
        cleanup,
      });
      const frame: ClientMessage = {
        type: 'subscribe',
        requestId,
        sinceSequence: options.sinceSequence ?? null,
        fileIds: options.fileIds ?? null,
      };
      if (!this.sendFrame(frame)) {
        this.pending.delete(requestId);
        cleanup();
        reject(
          new RpcClientError('connection_lost', 'failed to send subscribe', {
            requestId,
            method: 'subscribe',
          }),
        );
      }
    });
  }

  cancel(requestId: string): void {
    const pending = this.pending.get(requestId);
    if (!pending) return;
    this.pending.delete(requestId);
    pending.cleanup();
    this.sendFrame({ type: 'cancel', requestId });
    pending.reject(
      new RpcClientError('cancelled', 'request cancelled', {
        requestId,
        method: pending.method,
      }),
    );
  }

  private handleProtocolFailure(detail: string, requestId?: string): void {
    if (requestId && this.pending.has(requestId)) {
      const pending = this.pending.get(requestId)!;
      this.pending.delete(requestId);
      pending.cleanup();
      const error = new RpcClientError('protocol_error', detail, {
        requestId,
        method: pending.method,
      });
      pending.reject(error);
      for (const listener of this.protocolErrorListeners) listener(error);
      return;
    }
    // 无法定位具体请求：所有在途请求以协议错误结束（带各自方法/请求上下文）。
    const entries = Array.from(this.pending.entries());
    this.pending.clear();
    for (const [id, pending] of entries) {
      pending.cleanup();
      const error = new RpcClientError('protocol_error', detail, {
        requestId: id,
        method: pending.method,
      });
      pending.reject(error);
      for (const listener of this.protocolErrorListeners) listener(error);
    }
    if (entries.length === 0) {
      const error = new RpcClientError('protocol_error', detail);
      for (const listener of this.protocolErrorListeners) listener(error);
    }
  }

  private handleRawMessage(raw: string): void {
    const parsed = parseServerMessage(raw);
    if (!parsed.ok) {
      this.handleProtocolFailure(parsed.error, parsed.requestId);
      return;
    }
    const message = parsed.message;
    if (message.type === 'event') {
      const event: RpcEvent = {
        sequence: message.sequence,
        workspaceRevision: message.workspaceRevision,
        event: message.event,
      };
      for (const listener of this.eventListeners) listener(event);
      return;
    }
    const pending = this.pending.get(message.requestId);
    if (!pending) return; // 已取消/过期请求的迟到响应丢弃
    this.pending.delete(message.requestId);
    if (message.status === 'ok') {
      pending.resolve(message.result);
    } else {
      pending.reject(classifyServerError(message.error, message.requestId, pending.method));
    }
  }
}
