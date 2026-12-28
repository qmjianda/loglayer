import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type {
  ClientMessage,
  FileSnapshot,
  RpcResult,
  ServerMessage,
  WorkspaceSnapshot,
} from './generated/rpc';
import {
  collapseAllHiddenRuns,
  ensureBridge,
  exportVisibleContent,
  getOpenFileIds,
  getSearchMatchIndex,
  getSearchMatchPhysical,
  getNearestBookmarkPhysical,
  getNearestSearchRankAtPhysical,
  listDirectory,
  openFile,
  readDisplayRows,
  readProcessedLines,
  resetRpcClientForTests,
  revealPhysicalLine,
  searchWorkspace,
  setFileEncoding,
  setHiddenRunExpanded,
  syncAll,
  toggleBookmark,
  visualToPhysicalIndex,
} from './bridge_client';
import { useWorkspaceProjection } from './store/workspaceProjection';
import { FakeRpcSocket } from './test/fakeRpcSocket';

const defaultLayout = {
  displayLen: 3,
  hiddenRunCount: 0,
  expandedRunCount: 0,
  layoutRevision: 0,
};

function snapshot(sequence = 1, files: FileSnapshot[] = []): WorkspaceSnapshot {
  return {
    workspaceRevision: sequence,
    eventSequence: sequence,
    principal: { kind: 'local', id: null, displayName: 'local' },
    workspace: null,
    openFiles: files,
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
      size: 20,
      fingerprint: 'fp',
      encoding: 'utf-8',
      cutoffBytes: null,
    },
    name: `${fileId}.log`,
    size: 20,
    lineCount: 3,
    visibleLen: 3,
    matchCount: 0,
    encoding: 'utf-8',
    encodingLabel: 'UTF-8',
    encodingSource: 'auto',
    jsonLines: false,
    jsonFieldPaths: [],
    jsonFieldValues: {},
    layers: [],
    search: null,
    revision: 0,
    bookmarks: [],
    displayLayout: defaultLayout,
    watch: null,
  };
}

function requestIdOf(frame: ClientMessage): string | null {
  return frame.type === 'request' || frame.type === 'subscribe' ? frame.requestId : null;
}

function emitEvent(
  socket: FakeRpcSocket,
  event: ServerMessage extends infer _T ? import('./generated/rpc').RpcEvent : never,
) {
  socket.emit({ type: 'event', ...event } as unknown as ServerMessage);
}

async function waitFor(predicate: () => boolean, attempts = 50): Promise<void> {
  for (let i = 0; i < attempts; i += 1) {
    if (predicate()) return;
    await Promise.resolve();
  }
  throw new Error('condition not met');
}

beforeEach(() => {
  FakeRpcSocket.reset();
  resetRpcClientForTests();
  useWorkspaceProjection.getState().reset();
  vi.stubGlobal('WebSocket', FakeRpcSocket);
});

afterEach(() => {
  resetRpcClientForTests();
  vi.unstubAllGlobals();
});

describe('类型化 RPC 桥接适配', () => {
  it('订阅快照并把类型化事件转成既有信号', async () => {
    FakeRpcSocket.handler = (socket, frame) => {
      const id = requestIdOf(frame);
      if (!id) return;
      if (frame.type === 'subscribe')
        socket.respond(id, { kind: 'snapshot', snapshot: snapshot(3) });
      if (frame.type === 'request' && frame.command.kind === 'ready') {
        socket.respond(id, { kind: 'ack', ok: true });
      }
    };
    const api = await ensureBridge();
    if (!api) throw new Error('bridge init failed');
    const socket = FakeRpcSocket.instances[0];
    socket.open();
    await waitFor(() => useWorkspaceProjection.getState().workspaceRevision === 3);

    const fileLoaded = vi.fn();
    const pipelineFinished = vi.fn();
    const statsFinished = vi.fn();
    const operationStarted = vi.fn();
    const operationProgress = vi.fn();
    const operationError = vi.fn();
    const operationStatusChanged = vi.fn();
    const fileWatchUpdated = vi.fn();
    const workspaceOpened = vi.fn();
    const pendingFilesCount = vi.fn();
    api.fileLoaded.connect(fileLoaded);
    api.pipelineFinished.connect(pipelineFinished);
    api.statsFinished.connect(statsFinished);
    api.operationStarted.connect(operationStarted);
    api.operationProgress.connect(operationProgress);
    api.operationError.connect(operationError);
    api.operationStatusChanged.connect(operationStatusChanged);
    api.fileWatchUpdated?.connect(fileWatchUpdated);
    api.workspaceOpened.connect(workspaceOpened);
    api.pendingFilesCount.connect(pendingFilesCount);

    emitEvent(socket, {
      sequence: 4,
      workspaceRevision: 4,
      event: {
        kind: 'fileLoaded',
        file: fileSnapshot('f1'),
        localPath: '/logs/f1.log',
      },
    });
    expect(fileLoaded).toHaveBeenCalledWith(
      'f1',
      expect.objectContaining({
        name: 'f1.log',
        path: '/logs/f1.log',
        lineCount: 3,
        encoding: 'utf-8',
      }),
    );
    expect(useWorkspaceProjection.getState().files.f1?.visibleLen).toBe(3);

    const pipelineLayout = {
      displayLen: 2,
      hiddenRunCount: 1,
      expandedRunCount: 0,
      layoutRevision: 1,
    };
    emitEvent(socket, {
      sequence: 5,
      workspaceRevision: 5,
      event: {
        kind: 'pipelineFinished',
        fileId: 'f1',
        visibleLen: 2,
        matchCount: 1,
        revision: 1,
        displayLayout: pipelineLayout,
      },
    });
    expect(pipelineFinished).toHaveBeenCalledWith('f1', 2, 1, pipelineLayout);
    expect(useWorkspaceProjection.getState().files.f1?.displayLayout).toEqual(pipelineLayout);

    // 兼容缺少 displayLayout 的旧宿主事件：仅传三个参数
    pipelineFinished.mockClear();
    emitEvent(socket, {
      sequence: 5.2,
      workspaceRevision: 5,
      event: {
        kind: 'pipelineFinished',
        fileId: 'f1',
        visibleLen: 2,
        matchCount: 1,
        revision: 1,
      },
    } as unknown as Parameters<typeof emitEvent>[1]);
    expect(pipelineFinished).toHaveBeenCalledWith('f1', 2, 1);

    emitEvent(socket, {
      sequence: 5.5,
      workspaceRevision: 5,
      event: {
        kind: 'statsFinished',
        fileId: 'f1',
        stats: { l1: { count: 2, distribution: [1, 0.5] } },
      },
    });
    expect(statsFinished).toHaveBeenCalledWith(
      'f1',
      JSON.stringify({ l1: { count: 2, distribution: [1, 0.5] } }),
    );

    emitEvent(socket, {
      sequence: 6,
      workspaceRevision: 5,
      event: { kind: 'operationStarted', fileId: 'f1', operation: 'searching' },
    });
    emitEvent(socket, {
      sequence: 7,
      workspaceRevision: 5,
      event: { kind: 'operationProgress', fileId: 'f1', operation: 'searching', percent: 50 },
    });
    emitEvent(socket, {
      sequence: 8,
      workspaceRevision: 5,
      event: {
        kind: 'operationError',
        fileId: 'f1',
        operation: 'searching',
        error: { code: 'invalid_input', message: 'bad regex', requestId: 'r1', context: {} },
      },
    });
    emitEvent(socket, {
      sequence: 9,
      workspaceRevision: 5,
      event: { kind: 'operationStatusChanged', fileId: 'f1', status: 'ready', percent: 100 },
    });
    emitEvent(socket, {
      sequence: 10,
      workspaceRevision: 5,
      event: {
        kind: 'fileWatchUpdated',
        status: {
          fileId: 'f1',
          sessionId: 's1',
          revision: 1,
          sequence: 1,
          generation: 1,
          appendedTotal: 0,
          state: 'ready',
          change: 'unchanged',
          rawLineCount: 3,
          lineCount: 2,
          matchCount: 1,
          size: 20,
        },
      },
    });
    emitEvent(socket, {
      sequence: 11,
      workspaceRevision: 6,
      event: {
        kind: 'workspaceOpened',
        workspace: { id: 'ws-1', name: 'logs', displayRoot: null },
        localPath: '/logs',
      },
    });
    emitEvent(socket, {
      sequence: 12,
      workspaceRevision: 6,
      event: { kind: 'pendingFilesCount', count: 2 },
    });
    expect(operationStarted).toHaveBeenCalledWith('f1', 'searching');
    expect(operationProgress).toHaveBeenCalledWith('f1', 'searching', 50);
    expect(operationError).toHaveBeenCalledWith('f1', 'searching', 'bad regex');
    expect(operationStatusChanged).toHaveBeenCalledWith('f1', 'ready', 100);
    expect(fileWatchUpdated).toHaveBeenCalledWith(expect.objectContaining({ fileId: 'f1' }));
    expect(workspaceOpened).toHaveBeenCalledWith('/logs');
    expect(pendingFilesCount).toHaveBeenCalledWith(2);
  });

  it('导出函数经同一 RPC 客户端完成结构化调用', async () => {
    const calls: string[] = [];
    FakeRpcSocket.handler = (socket, frame) => {
      const id = requestIdOf(frame);
      if (!id) return;
      if (frame.type === 'subscribe') {
        socket.respond(id, { kind: 'snapshot', snapshot: snapshot(1) });
        return;
      }
      if (frame.type !== 'request') return;
      const command = frame.command;
      calls.push(command.kind);
      let result: RpcResult;
      switch (command.kind) {
        case 'open_file':
          result = { kind: 'file_info', file: fileSnapshot('f1') };
          break;
        case 'set_file_encoding':
          result = { kind: 'ack', ok: true };
          break;
        case 'list_open_files':
          result = { kind: 'open_files', fileIds: ['f1', 'f2'] };
          break;
        case 'list_directory':
          result = {
            kind: 'directory_entries',
            entries: [{ name: 'a.log', path: '/tmp/a.log', isDir: false, size: 10 }],
          };
          break;
        case 'read_visible_lines':
          result = {
            kind: 'visible_lines',
            lines: {
              rows: [{ index: 0, content: 'alpha' }, null, { index: 2, content: 'gamma' }],
              sessionId: 's1',
              revision: 2,
            },
          };
          break;
        case 'toggle_bookmark':
          result = {
            kind: 'bookmarks',
            bookmarks: [{ lineIndex: 2, comment: 'note', anchor: null }],
          };
          break;
        case 'get_search_match_index':
          result = { kind: 'search_match_index', visualIndex: 4 };
          break;
        case 'visual_to_physical_index':
          result = { kind: 'physical_index', physicalIndex: 2 };
          break;
        case 'search_workspace':
          result = {
            kind: 'workspace_search',
            result: {
              root: command.root,
              query: command.query,
              files: [
                {
                  path: '/root/a.log',
                  name: 'a.log',
                  matches: [{ line: 1, content: 'needle' }],
                },
              ],
              total: 1,
              truncated: false,
              durationMs: 3,
              error: null,
            },
          };
          break;
        case 'export_visible_content':
          result = {
            kind: 'export_content',
            export: {
              content: 'line1\nline2\n',
              filename: 'a_filtered.csv',
              truncated: false,
              lineCount: 2,
              format: command.format,
            },
          };
          break;
        default:
          socket.respondError(id, 'unavailable', `unexpected ${command.kind}`);
          return;
      }
      socket.respond(id, result);
    };
    const api = await ensureBridge();
    if (!api) throw new Error('bridge init failed');
    const socket = FakeRpcSocket.instances[0];
    socket.open();
    await waitFor(() => socket.sent.some((f) => f.type === 'subscribe'));

    await expect(openFile('f1', '/tmp/a.log')).resolves.toBe(true);
    await expect(setFileEncoding('f1', 'gbk')).resolves.toBe(true);
    await expect(getOpenFileIds()).resolves.toEqual(['f1', 'f2']);
    await expect(listDirectory('/tmp')).resolves.toEqual([
      { name: 'a.log', path: '/tmp/a.log', isDir: false, size: 10 },
    ]);
    await expect(readProcessedLines('f1', 0, 3, 's1', 2)).resolves.toEqual([
      { index: 0, content: 'alpha' },
      null,
      { index: 2, content: 'gamma' },
    ]);
    await expect(toggleBookmark('f1', 2)).resolves.toEqual({ 2: 'note' });
    await expect(getSearchMatchIndex('f1', 0)).resolves.toBe(4);
    await expect(visualToPhysicalIndex('f1', 2)).resolves.toBe(2);
    await expect(searchWorkspace('/root', 'needle')).resolves.toMatchObject({
      total: 1,
      files: [{ name: 'a.log', matches: [{ line: 1, content: 'needle' }] }],
    });
    await expect(exportVisibleContent('f1', 'csv')).resolves.toMatchObject({
      content: 'line1\nline2\n',
      format: 'csv',
      lineCount: 2,
    });
    expect(calls).toEqual([
      'open_file',
      'set_file_encoding',
      'list_open_files',
      'list_directory',
      'read_visible_lines',
      'toggle_bookmark',
      'get_search_match_index',
      'visual_to_physical_index',
      'search_workspace',
      'export_visible_content',
    ]);

    // 请求失败按契约返回降级值
    FakeRpcSocket.handler = (sock, frame) => {
      const id = requestIdOf(frame);
      if (id && frame.type === 'request') sock.respondError(id, 'invalid_input', 'bad input');
    };
    await expect(openFile('f1', '/tmp/missing.log')).resolves.toBe(false);
    await expect(getOpenFileIds()).resolves.toBeNull();
    await expect(visualToPhysicalIndex('f1', 0)).resolves.toBe(-1);
    await expect(readProcessedLines('f1', 0, 10)).resolves.toEqual([]);
  });

  it('导出源变化错误转换为可读中文提示', async () => {
    FakeRpcSocket.handler = (socket, frame) => {
      const id = requestIdOf(frame);
      if (!id) return;
      if (frame.type === 'subscribe') {
        socket.respond(id, { kind: 'snapshot', snapshot: snapshot(1) });
        return;
      }
      if (frame.type === 'request' && frame.command.kind === 'export_visible_content') {
        socket.respondError(id, 'unavailable', 'file_view_unavailable');
      }
    };
    const api = await ensureBridge();
    if (!api) throw new Error('bridge init failed');
    const socket = FakeRpcSocket.instances[0];
    socket.open();
    await waitFor(() => socket.sent.some((f) => f.type === 'subscribe'));

    await expect(exportVisibleContent('f1', 'txt')).resolves.toEqual({
      error: '导出失败: 源文件已发生变化，请等待刷新或重新打开后重试',
    });
  });

  it('syncAll 在前端早于宿主提交时静默跳过 not_found 而不报错', async () => {
    FakeRpcSocket.handler = (socket, frame) => {
      const id = requestIdOf(frame);
      if (!id) return;
      if (frame.type === 'subscribe') {
        socket.respond(id, { kind: 'snapshot', snapshot: snapshot(1) });
        return;
      }
      if (frame.type === 'request' && frame.command.kind === 'apply_view') {
        socket.respondError(id, 'not_found', 'file is not open');
      }
    };
    const api = await ensureBridge();
    if (!api) throw new Error('bridge init failed');
    const socket = FakeRpcSocket.instances[0];
    socket.open();
    await waitFor(() => socket.sent.some((f) => f.type === 'subscribe'));
    const onError = vi.fn();
    api.operationError.connect(onError);

    const controller = syncAll('not-open-yet', [], null);
    await waitFor(() => socket.sent.some((f) => f.type === 'request'));
    await new Promise((resolve) => setTimeout(resolve, 0));

    expect(controller).toBeInstanceOf(AbortController);
    expect(onError).not.toHaveBeenCalled();
  });

  it('显示行窗口/折叠布局/物理行导航 RPC 适配', async () => {
    const expandedLayout = {
      displayLen: 5,
      hiddenRunCount: 1,
      expandedRunCount: 1,
      layoutRevision: 2,
    };
    FakeRpcSocket.handler = (socket, frame) => {
      const id = requestIdOf(frame);
      if (!id) return;
      if (frame.type === 'subscribe') {
        socket.respond(id, { kind: 'snapshot', snapshot: snapshot(1) });
        return;
      }
      if (frame.type !== 'request') return;
      switch (frame.command.kind) {
        case 'read_display_rows':
          socket.respond(id, {
            kind: 'display_rows',
            lines: {
              rows: [
                { kind: 'fold_placeholder', runStart: 0, runLen: 2 },
                {
                  kind: 'line',
                  index: 2,
                  content: 'ERROR alpha',
                  segments: [],
                  visualIndex: 0,
                  hidden: false,
                  fold: { runStart: 3, runLen: 1, expanded: false },
                },
              ],
              sessionId: 's1',
              revision: 1,
              layout: { ...expandedLayout, displayLen: 3, expandedRunCount: 0, layoutRevision: 1 },
            },
          });
          break;
        case 'set_hidden_run_expanded':
          socket.respond(id, { kind: 'display_layout', layout: expandedLayout });
          break;
        case 'reveal_physical_line':
          socket.respond(id, {
            kind: 'reveal_line',
            displayIndex: 4,
            layout: expandedLayout,
          });
          break;
        case 'collapse_all_hidden_runs':
          socket.respond(id, {
            kind: 'display_layout',
            layout: { ...expandedLayout, expandedRunCount: 0 },
          });
          break;
        case 'get_search_match_physical':
          socket.respond(id, { kind: 'search_match_physical', physicalIndex: 7 });
          break;
        case 'get_nearest_search_rank_at_physical':
          socket.respond(id, { kind: 'search_rank', rank: 3 });
          break;
        case 'get_nearest_bookmark_physical':
          socket.respond(id, { kind: 'nearest_bookmark_physical', physicalIndex: 9 });
          break;
        default:
          socket.respondError(id, 'unavailable', `unexpected ${frame.command.kind}`);
      }
    };
    const api = await ensureBridge();
    if (!api) throw new Error('bridge init failed');
    const socket = FakeRpcSocket.instances[0];
    socket.open();
    await waitFor(() => socket.sent.some((f) => f.type === 'subscribe'));

    const display = await readDisplayRows('f1', 0, 30, 's1', 1, 1);
    expect(display?.rows).toHaveLength(2);
    expect(display?.rows[0]).toEqual({ kind: 'fold_placeholder', runStart: 0, runLen: 2 });
    expect(display?.layout.hiddenRunCount).toBe(1);
    const readCommand = socket.sent.find(
      (f) => f.type === 'request' && f.command.kind === 'read_display_rows',
    );
    expect(readCommand?.type === 'request' && readCommand.command).toMatchObject({
      kind: 'read_display_rows',
      startRow: 0,
      count: 30,
      layoutRevision: 1,
    });

    // 省略可选参数时以 null 传给宿主
    await readDisplayRows('f1', 0, 5);
    const minimalRead = socket.sent
      .filter((f) => f.type === 'request' && f.command.kind === 'read_display_rows')
      .at(-1);
    expect(minimalRead?.type === 'request' && minimalRead.command).toMatchObject({
      sessionId: null,
      revision: null,
      layoutRevision: null,
    });

    await expect(setHiddenRunExpanded('f1', 3, true)).resolves.toEqual(expandedLayout);
    await expect(revealPhysicalLine('f1', 3)).resolves.toEqual({
      displayIndex: 4,
      layout: expandedLayout,
    });
    await expect(getSearchMatchPhysical('f1', 2)).resolves.toBe(7);
    await expect(getNearestSearchRankAtPhysical('f1', 3, 'next')).resolves.toBe(3);
    await expect(getNearestBookmarkPhysical('f1', 7, 'prev')).resolves.toBe(9);
    await expect(collapseAllHiddenRuns('f1')).resolves.toMatchObject({
      expandedRunCount: 0,
      layoutRevision: expandedLayout.layoutRevision,
    });

    // 宿主返回错误时按契约降级，允许调用方重试
    FakeRpcSocket.handler = (sock, frame) => {
      const id = requestIdOf(frame);
      if (id && frame.type === 'request') sock.respondError(id, 'invalid_input', 'bad input');
    };
    await expect(readDisplayRows('f1', 0, 5)).resolves.toBeNull();
    await expect(setHiddenRunExpanded('f1', 3, true)).resolves.toBeNull();
    await expect(revealPhysicalLine('f1', 3)).resolves.toBeNull();
    await expect(getSearchMatchPhysical('f1', 2)).resolves.toBe(-1);
    await expect(getNearestSearchRankAtPhysical('f1', 3, 'next')).resolves.toBe(-1);
    await expect(getNearestBookmarkPhysical('f1', 7, 'prev')).resolves.toBe(-1);
    await expect(collapseAllHiddenRuns('f1')).resolves.toBeNull();
  });

  it('读取显示行遇到过期布局/视图版本时自动回读最新布局', async () => {
    let readCalls = 0;
    FakeRpcSocket.handler = (socket, frame) => {
      const id = requestIdOf(frame);
      if (!id) return;
      if (frame.type === 'subscribe') {
        socket.respond(id, { kind: 'snapshot', snapshot: snapshot(1) });
        return;
      }
      if (frame.type !== 'request') return;
      if (frame.command.kind === 'read_display_rows') {
        readCalls += 1;
        if (frame.command.layoutRevision !== null) {
          socket.respondError(id, 'stale', 'stale display layout', {
            currentLayoutRevision: '3',
          });
          return;
        }
        socket.respond(id, {
          kind: 'display_rows',
          lines: {
            rows: [],
            sessionId: 's2',
            revision: 2,
            layout: {
              displayLen: 0,
              hiddenRunCount: 0,
              expandedRunCount: 0,
              layoutRevision: 3,
              searchMatchCount: 0,
            },
          },
        });
        return;
      }
      socket.respondError(id, 'unavailable', `unexpected ${frame.command.kind}`);
    };
    const api = await ensureBridge();
    if (!api) throw new Error('bridge init failed');
    const socket = FakeRpcSocket.instances[0];
    socket.open();
    await waitFor(() => socket.sent.some((f) => f.type === 'subscribe'));

    const result = await readDisplayRows('f1', 0, 5, 's1', 1, 2);
    expect(result?.layout.layoutRevision).toBe(3);
    expect(readCalls).toBe(2);
    const lastRead = socket.sent
      .filter((f) => f.type === 'request' && f.command.kind === 'read_display_rows')
      .at(-1);
    expect(lastRead?.type === 'request' && lastRead.command).toMatchObject({
      sessionId: null,
      revision: null,
      layoutRevision: null,
    });
  });
});
