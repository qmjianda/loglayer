import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type {
  ClientMessage,
  FileSnapshot,
  RpcResult,
  ServerMessage,
  TextInspectionDto,
  WorkspaceSnapshot,
} from './generated/rpc';
import { FakeRpcSocket } from './test/fakeRpcSocket';
import {
  cancelInvalidLogConversion,
  fetchEncodings,
  getInvalidLogConversion,
  inspectTextFile,
  openFileDetailed,
  resetRpcClientForTests,
  setFileEncodingDetailed,
  startInvalidLogConversion,
} from './bridge_client';
import type { TextInspection } from './utils/invalidLogFile';

const inspection: TextInspection = {
  schemaVersion: 1,
  status: 'invalid_text',
  encoding: 'utf-8',
  encodingLabel: 'UTF-8',
  requestedEncoding: 'utf-8',
  invalidBytes: 1,
  nulCount: 1,
  maxInvalidSpan: 1,
  samples: [],
  convertible: true,
  policies: [{ id: 'replace-invalid-nul-v1', label: '替换', description: '规则', lossy: true }],
  candidateEncodings: [],
  preview: 'ERROR \ufffd\u2400',
  previewTruncated: false,
  snapshot: {
    path: '/logs/bad.log',
    device: 1,
    inode: 2,
    size: 10,
    mtimeMs: 1,
    cutoffByte: 10,
    sha256: 'b'.repeat(64),
  },
};

const inspectionDto: TextInspectionDto = {
  ...inspection,
  encodingSource: null,
  recommendedEncoding: null,
  alternateEncodings: [],
  policyId: 'replace-invalid-nul-v1',
  reason: 'invalid_bytes_and_nul',
};

function snapshot(): WorkspaceSnapshot {
  return {
    workspaceRevision: 1,
    eventSequence: 1,
    principal: { kind: 'local', id: null, displayName: 'local' },
    workspace: null,
    openFiles: [],
    pendingCliFiles: 0,
  };
}

function fileSnapshot(fileId: string): FileSnapshot {
  return {
    fileId,
    sourceId: `src-${fileId}`,
    sourceVersion: {
      sourceId: `src-${fileId}`,
      generation: 1,
      size: 10,
      fingerprint: 'fp',
      encoding: 'utf-8',
      cutoffBytes: null,
    },
    name: 'a.log',
    size: 10,
    lineCount: 1,
    visibleLen: 1,
    matchCount: 0,
    encoding: 'utf-8',
    encodingLabel: 'UTF-8',
    encodingSource: 'user',
    jsonLines: false,
    jsonFieldPaths: [],
    jsonFieldValues: {},
    layers: [],
    search: null,
    revision: 0,
    bookmarks: [],
    displayLayout: {
      displayLen: 1,
      hiddenRunCount: 0,
      expandedRunCount: 0,
      layoutRevision: 0,
    },
    watch: null,
  };
}

type RequestHandler = (
  socket: FakeRpcSocket,
  requestId: string,
  command: Extract<ClientMessage, { type: 'request' }>['command'],
) => void;

function installHandler(handler: RequestHandler) {
  FakeRpcSocket.handler = (socket, frame) => {
    if (frame.type === 'subscribe') {
      socket.respond(frame.requestId, { kind: 'snapshot', snapshot: snapshot() });
      return;
    }
    if (frame.type === 'request') {
      handler(socket, frame.requestId, frame.command);
    }
  };
}

function startRpc<T>(run: () => Promise<T>): Promise<T> {
  const promise = run();
  const socket = FakeRpcSocket.instances[0];
  if (!socket) throw new Error('RPC socket was not created');
  socket.open();
  return promise;
}

beforeEach(() => {
  FakeRpcSocket.reset();
  resetRpcClientForTests();
  vi.stubGlobal('WebSocket', FakeRpcSocket);
});

afterEach(() => {
  resetRpcClientForTests();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe('openFileDetailed', () => {
  it('成功返回 ok 并发送类型化 open_file', async () => {
    const seen: unknown[] = [];
    installHandler((socket, requestId, command) => {
      seen.push(command);
      socket.respond(requestId, { kind: 'file_info', file: fileSnapshot('f1') });
    });
    const result = await startRpc(() => openFileDetailed('f1', '/logs/a.log', 'utf-8'));
    expect(result).toEqual({ ok: true });
    expect(seen[0]).toEqual({
      kind: 'open_file',
      fileId: 'f1',
      path: '/logs/a.log',
      encoding: 'utf-8',
    });
  });

  it('非法文件错误保留结构化检查结果与错误码', async () => {
    installHandler((socket, requestId) => {
      socket.respondError(
        requestId,
        'invalid_text_file',
        'invalid text file',
        { code: 'invalid_text_file', status: 'invalid_text' },
        inspectionDto,
      );
    });
    const result = await startRpc(() => openFileDetailed('f1', '/logs/bad.log', 'utf-8'));
    expect(result.ok).toBe(false);
    expect(result.code).toBe('invalid_text_file');
    expect(result.status).toBe('invalid_text');
    expect(result.inspection?.convertible).toBe(true);
    expect(result.inspection?.snapshot?.sha256).toBe('b'.repeat(64));
  });

  it('普通打开失败返回 open_failed，连接中断等错误抛出', async () => {
    installHandler((socket, requestId) => {
      socket.respondError(requestId, 'not_found', 'missing');
    });
    await expect(startRpc(() => openFileDetailed('f1', '/logs/missing.log'))).resolves.toEqual({
      ok: false,
      code: 'open_failed',
    });

    resetRpcClientForTests();
    FakeRpcSocket.reset();
    FakeRpcSocket.handler = null;
    installHandler((socket, requestId) => socket.respondError(requestId, 'internal', 'boom'));
    await expect(startRpc(() => openFileDetailed('f1', '/logs/x.log'))).rejects.toMatchObject({
      name: 'RpcClientError',
      code: 'internal',
    });
  });
});

describe('inspectTextFile / fetchEncodings', () => {
  it('返回规范化检查结果并发送查询参数', async () => {
    const seen: unknown[] = [];
    installHandler((socket, requestId, command) => {
      seen.push(command);
      socket.respond(requestId, { kind: 'text_inspection', inspection: inspectionDto });
    });
    const result = await startRpc(() => inspectTextFile('/logs/bad.log', 'gbk'));
    expect(result.status).toBe('invalid_text');
    expect(seen[0]).toEqual({
      kind: 'inspect_text_file',
      path: '/logs/bad.log',
      encoding: 'gbk',
    });
  });

  it('服务端错误向上抛出，畸形检查结果抛协议错误', async () => {
    installHandler((socket, requestId) => {
      socket.respondError(requestId, 'invalid_input', 'Unsupported encoding');
    });
    await expect(startRpc(() => inspectTextFile('/logs/a.log', 'bad'))).rejects.toMatchObject({
      name: 'RpcClientError',
      code: 'invalid_input',
      message: 'Unsupported encoding',
    });

    resetRpcClientForTests();
    FakeRpcSocket.reset();
    installHandler((socket, requestId) => {
      socket.respond(requestId, {
        kind: 'text_inspection',
        inspection: { ...inspectionDto, status: 'weird' as TextInspectionDto['status'] },
      });
    });
    await expect(startRpc(() => inspectTextFile('/logs/a.log'))).rejects.toMatchObject({
      name: 'RpcClientError',
    });
  });

  it('fetchEncodings 返回编码列表', async () => {
    installHandler((socket, requestId, command) => {
      expect(command.kind).toBe('get_encodings');
      socket.respond(requestId, {
        kind: 'encoding_options',
        encodings: [{ id: 'utf-8', label: 'UTF-8' }],
      });
    });
    await expect(startRpc(() => fetchEncodings())).resolves.toEqual([
      { id: 'utf-8', label: 'UTF-8' },
    ]);
  });
});

describe('invalid log conversion APIs', () => {
  it('缺少快照时本地直接拒绝，不发请求', async () => {
    const result = await startInvalidLogConversion(
      '/logs/bad.log',
      { ...inspection, snapshot: null },
      'replace-invalid-nul-v1',
    );
    expect(result).toEqual({ ok: false, code: 'invalid_snapshot' });
    expect(FakeRpcSocket.instances).toHaveLength(0);
  });

  it('提交转换携带路径、编码、策略和确认快照并解析操作', async () => {
    const seen: unknown[] = [];
    installHandler((socket, requestId, command) => {
      seen.push(command);
      socket.respond(requestId, {
        kind: 'conversion_started',
        operation: { operationId: 'conv-1', status: 'queued', progress: 0 },
      });
    });
    const result = await startRpc(() =>
      startInvalidLogConversion('/logs/bad.log', inspection, 'replace-invalid-nul-v1'),
    );
    expect(result.ok).toBe(true);
    expect(result.operation?.operationId).toBe('conv-1');
    expect(seen[0]).toEqual({
      kind: 'convert_invalid_log',
      path: '/logs/bad.log',
      encoding: 'utf-8',
      policyId: 'replace-invalid-nul-v1',
      snapshot: inspection.snapshot,
    });
  });

  it('队列满/只读等错误映射为结构化失败码', async () => {
    installHandler((socket, requestId) => {
      socket.respondError(requestId, 'unavailable', 'full', { code: 'conversion_queue_full' });
    });
    const result = await startRpc(() =>
      startInvalidLogConversion('/logs/bad.log', inspection, 'replace-invalid-nul-v1'),
    );
    expect(result.ok).toBe(false);
    expect(result.code).toBe('conversion_queue_full');
  });

  it('轮询转换结果并校验状态字段', async () => {
    installHandler((socket, requestId, command) => {
      expect(command).toEqual({ kind: 'get_invalid_log_conversion', operationId: 'conv-1' });
      socket.respond(requestId, {
        kind: 'conversion_operation',
        operation: {
          operationId: 'conv-1',
          status: 'succeeded',
          progress: 1,
          result: { ok: true, outputPath: '/out/x.log', outputFile: 'x.log' },
        },
      });
    });
    const current = await startRpc(() => getInvalidLogConversion('conv-1'));
    expect(current.status).toBe('succeeded');
    expect(current.result?.outputPath).toBe('/out/x.log');

    resetRpcClientForTests();
    FakeRpcSocket.reset();
    installHandler((socket, requestId) => {
      socket.respond(requestId, {
        kind: 'conversion_operation',
        operation: { operationId: 'conv-1', status: 'bogus', progress: 0 },
      });
    });
    await expect(startRpc(() => getInvalidLogConversion('conv-1'))).rejects.toMatchObject({
      name: 'RpcClientError',
    });
  });

  it('取消转换发送取消命令，未知操作返回 null', async () => {
    const seen: unknown[] = [];
    installHandler((socket, requestId, command) => {
      seen.push(command);
      socket.respond(requestId, {
        kind: 'conversion_operation',
        operation: { operationId: 'conv-1', status: 'cancelled', progress: 0.2 },
      });
    });
    const result = await startRpc(() => cancelInvalidLogConversion('conv-1'));
    expect(result?.status).toBe('cancelled');
    expect(seen[0]).toEqual({ kind: 'cancel_invalid_log_conversion', operationId: 'conv-1' });

    resetRpcClientForTests();
    FakeRpcSocket.reset();
    installHandler((socket, requestId) => {
      socket.respondError(requestId, 'not_found', 'missing');
    });
    await expect(startRpc(() => cancelInvalidLogConversion('conv-x'))).resolves.toBeNull();
  });
});

describe('setFileEncodingDetailed', () => {
  it('成功返回 ok', async () => {
    const seen: unknown[] = [];
    installHandler((socket, requestId, command) => {
      seen.push(command);
      socket.respond(requestId, { kind: 'ack', ok: true });
    });
    await expect(startRpc(() => setFileEncodingDetailed('f1', 'gbk'))).resolves.toEqual({
      ok: true,
    });
    expect(seen[0]).toEqual({ kind: 'set_file_encoding', fileId: 'f1', encoding: 'gbk' });
  });

  it('编码不匹配保留候选编码与检查结果', async () => {
    installHandler((socket, requestId) => {
      socket.respondError(
        requestId,
        'encoding_mismatch',
        'encoding mismatch',
        { code: 'encoding_mismatch', status: 'encoding_mismatch' },
        {
          ...inspectionDto,
          status: 'encoding_mismatch',
          convertible: false,
          policies: [],
          candidateEncodings: [{ id: 'gbk', label: 'GBK' }],
          recommendedEncoding: 'gbk',
        },
      );
    });
    const result = await startRpc(() => setFileEncodingDetailed('f1', 'utf-8'));
    expect(result.ok).toBe(false);
    expect(result.status).toBe('encoding_mismatch');
    expect(result.inspection?.recommendedEncoding).toBe('gbk');
  });

  it('未知编码映射为 unsupported_encoding', async () => {
    installHandler((socket, requestId) => {
      socket.respondError(requestId, 'invalid_input', 'Unsupported encoding');
    });
    await expect(startRpc(() => setFileEncodingDetailed('f1', 'bad'))).resolves.toEqual({
      ok: false,
      code: 'unsupported_encoding',
    });
  });
});
