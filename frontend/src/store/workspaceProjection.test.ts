import { beforeEach, describe, expect, it } from 'vitest';
import type { FileSnapshot, RpcEvent, RpcEventKind, WorkspaceSnapshot } from '../generated/rpc';
import {
  MAX_RECENT_EVENTS,
  isResponseStale,
  selectProjectedFile,
  selectProjectedFiles,
  useWorkspaceProjection,
} from './workspaceProjection';

function fileSnapshot(fileId: string, overrides: Partial<FileSnapshot> = {}): FileSnapshot {
  return {
    fileId,
    sourceId: `src-${fileId}`,
    sourceVersion: {
      sourceId: `src-${fileId}`,
      generation: 1,
      size: 100,
      fingerprint: 'fp',
      encoding: 'utf-8',
      cutoffBytes: null,
    },
    name: `${fileId}.log`,
    size: 100,
    lineCount: 10,
    visibleLen: 10,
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
    displayLayout: {
      displayLen: 10,
      hiddenRunCount: 0,
      expandedRunCount: 0,
      layoutRevision: 0,
    },
    watch: null,
    ...overrides,
  };
}

const defaultDisplayLayout = {
  displayLen: 10,
  hiddenRunCount: 0,
  expandedRunCount: 0,
  layoutRevision: 0,
};

function snapshot(revision: number, sequence: number, files: FileSnapshot[]): WorkspaceSnapshot {
  return {
    workspaceRevision: revision,
    eventSequence: sequence,
    principal: { kind: 'local', id: null, displayName: 'local' },
    workspace: { id: 'ws-1', name: 'logs', displayRoot: null },
    openFiles: files,
    pendingCliFiles: 0,
  };
}

function event(sequence: number, workspaceRevision: number, kind: RpcEventKind): RpcEvent {
  return { sequence, workspaceRevision, event: kind };
}

beforeEach(() => {
  useWorkspaceProjection.getState().reset();
});

describe('workspaceProjection 快照与事件投影', () => {
  it('快照整体替换投影并保留稳定顺序', () => {
    const store = useWorkspaceProjection.getState();
    store.applySnapshot(snapshot(4, 12, [fileSnapshot('b'), fileSnapshot('a')]));
    const state = useWorkspaceProjection.getState();
    expect(state.workspaceRevision).toBe(4);
    expect(state.eventSequence).toBe(12);
    expect(state.principal?.kind).toBe('local');
    expect(state.workspace?.name).toBe('logs');
    expect(selectProjectedFiles(state).map((f) => f.fileId)).toEqual(['b', 'a']);
    expect(selectProjectedFile('a')(state)?.name).toBe('a.log');
  });

  it('按 sequence/revision 丢弃重复、乱序与旧 revision 事件', () => {
    useWorkspaceProjection.getState().applySnapshot(snapshot(3, 10, [fileSnapshot('a')]));
    const applyEvent = useWorkspaceProjection.getState().applyEvent;

    expect(
      applyEvent(
        event(11, 4, {
          kind: 'pipelineFinished',
          fileId: 'a',
          visibleLen: 4,
          matchCount: 2,
          revision: 1,
        }),
      ),
    ).toBe(true);
    // 重复/更小 sequence 丢弃
    expect(
      applyEvent(
        event(11, 4, {
          kind: 'pipelineFinished',
          fileId: 'a',
          visibleLen: 99,
          matchCount: 99,
          revision: 2,
        }),
      ),
    ).toBe(false);
    // 更高 sequence 但旧 revision 丢弃
    expect(
      applyEvent(
        event(12, 2, {
          kind: 'pipelineFinished',
          fileId: 'a',
          visibleLen: 99,
          matchCount: 99,
          revision: 2,
        }),
      ),
    ).toBe(false);
    const state = useWorkspaceProjection.getState();
    expect(state.eventSequence).toBe(11);
    expect(state.workspaceRevision).toBe(4);
    expect(state.files.a.visibleLen).toBe(4);
    expect(state.files.a.matchCount).toBe(2);
  });

  it('文件生命周期/书签/watch/操作状态事件更新对应字段', () => {
    const store = useWorkspaceProjection.getState();
    store.applySnapshot(snapshot(1, 1, []));

    const apply = useWorkspaceProjection.getState().applyEvent;
    expect(apply(event(2, 2, { kind: 'fileLoaded', file: fileSnapshot('f1') }))).toBe(true);
    expect(
      apply(event(3, 3, { kind: 'operationStarted', fileId: 'f1', operation: 'searching' })),
    ).toBe(true);
    expect(
      apply(
        event(4, 3, {
          kind: 'operationProgress',
          fileId: 'f1',
          operation: 'searching',
          percent: 55,
        }),
      ),
    ).toBe(true);
    expect(useWorkspaceProjection.getState().operations.f1).toMatchObject({
      operation: 'searching',
      percent: 55,
    });
    expect(
      apply(
        event(5, 4, {
          kind: 'pipelineFinished',
          fileId: 'f1',
          visibleLen: 6,
          matchCount: 3,
          revision: 2,
        }),
      ),
    ).toBe(true);
    expect(useWorkspaceProjection.getState().operations.f1).toBeUndefined();
    expect(useWorkspaceProjection.getState().files.f1).toMatchObject({
      visibleLen: 6,
      matchCount: 3,
      revision: 2,
    });

    expect(
      apply(
        event(6, 5, {
          kind: 'bookmarksChanged',
          fileId: 'f1',
          bookmarks: [{ lineIndex: 2, comment: 'check', anchor: null }],
        }),
      ),
    ).toBe(true);
    expect(useWorkspaceProjection.getState().files.f1.bookmarks[0].comment).toBe('check');

    expect(
      apply(
        event(7, 6, {
          kind: 'fileWatchUpdated',
          status: {
            fileId: 'f1',
            sessionId: 's1',
            revision: 3,
            sequence: 1,
            generation: 1,
            appendedTotal: 2,
            state: 'ready',
            change: 'append',
            rawLineCount: 12,
            lineCount: 8,
            matchCount: 3,
            size: 120,
          },
        }),
      ),
    ).toBe(true);
    expect(useWorkspaceProjection.getState().files.f1.watch?.change).toBe('append');

    expect(
      apply(
        event(8, 7, {
          kind: 'operationError',
          fileId: 'f1',
          operation: 'filtering',
          error: {
            code: 'invalid_input',
            message: 'bad regex',
            requestId: 'r1',
            context: {},
          },
        }),
      ),
    ).toBe(true);
    expect(useWorkspaceProjection.getState().operations.f1.error).toBe('bad regex');

    expect(apply(event(9, 8, { kind: 'fileClosed', fileId: 'f1' }))).toBe(true);
    expect(useWorkspaceProjection.getState().files.f1).toBeUndefined();
    expect(useWorkspaceProjection.getState().fileOrder).toEqual([]);
  });

  it('旧文件/切换面板后的过期响应可通过 revision 判定丢弃', () => {
    const store = useWorkspaceProjection.getState();
    store.applySnapshot(snapshot(5, 10, [fileSnapshot('f1'), fileSnapshot('f2')]));
    const state = useWorkspaceProjection.getState();
    expect(isResponseStale(state, 4)).toBe(true);
    expect(isResponseStale(state, 5)).toBe(false);
    // 切换后旧文件事件已在服务端被栅栏丢弃；即使伪造到达也无效
    expect(
      state.applyEvent(
        event(11, 5, {
          kind: 'pipelineFinished',
          fileId: 'removed-file',
          visibleLen: 1,
          matchCount: 1,
          revision: 1,
        }),
      ),
    ).toBe(true);
    expect(useWorkspaceProjection.getState().files['removed-file']).toBeUndefined();
  });

  it('重连新快照替换状态并忽略旧 sequence 事件', () => {
    const store = useWorkspaceProjection.getState();
    store.applySnapshot(snapshot(2, 20, [fileSnapshot('old')]));
    store.applyEvent(event(21, 3, { kind: 'fileClosed', fileId: 'old' }));

    // 断线后服务端状态变化，重连下发新快照
    store.applySnapshot(snapshot(9, 50, [fileSnapshot('new', { visibleLen: 7 })]));
    let state = useWorkspaceProjection.getState();
    expect(state.workspaceRevision).toBe(9);
    expect(state.eventSequence).toBe(50);
    expect(state.files.old).toBeUndefined();
    expect(state.files.new.visibleLen).toBe(7);

    // 重放旧事件（已应用或旧 revision）被忽略
    expect(state.applyEvent(event(49, 9, { kind: 'fileClosed', fileId: 'new' }))).toBe(false);
    expect(state.applyEvent(event(30, 8, { kind: 'fileClosed', fileId: 'new' }))).toBe(false);
    state = useWorkspaceProjection.getState();
    expect(state.files.new).toBeDefined();
    expect(state.eventSequence).toBe(50);

    // 重连后的新事件正常应用
    expect(
      state.applyEvent(
        event(51, 10, {
          kind: 'bookmarksChanged',
          fileId: 'new',
          bookmarks: [{ lineIndex: 1, comment: '', anchor: null }],
        }),
      ),
    ).toBe(true);
    expect(useWorkspaceProjection.getState().files.new.bookmarks).toHaveLength(1);
  });

  it('记录有界最近事件摘要供诊断视图展示且忽略被丢弃事件', () => {
    const store = useWorkspaceProjection.getState();
    store.applySnapshot(snapshot(1, 1, []));
    const apply = useWorkspaceProjection.getState().applyEvent;

    expect(apply(event(2, 2, { kind: 'fileLoaded', file: fileSnapshot('f1') }))).toBe(true);
    // 重复事件被拒绝，不进入事件流
    expect(apply(event(2, 2, { kind: 'fileClosed', fileId: 'f1' }))).toBe(false);
    expect(
      apply(
        event(3, 3, {
          kind: 'pipelineFinished',
          fileId: 'f1',
          visibleLen: 4,
          matchCount: 2,
          revision: 1,
          displayLayout: defaultDisplayLayout,
        }),
      ),
    ).toBe(true);

    let state = useWorkspaceProjection.getState();
    expect(state.recentEvents).toHaveLength(2);
    expect(state.recentEvents[0]).toMatchObject({ sequence: 2 });
    expect(state.recentEvents[0].summary).toContain('fileLoaded: f1');
    expect(state.recentEvents[1].summary).toContain('pipelineFinished: f1 visible=4 matches=2');

    // 高频进度事件不挤占事件流
    for (let i = 0; i < 60; i += 1) {
      expect(
        apply(
          event(4 + i, 4 + i, {
            kind: 'operationProgress',
            fileId: 'f1',
            operation: 'indexing',
            percent: i,
          }),
        ),
      ).toBe(true);
    }
    state = useWorkspaceProjection.getState();
    expect(state.recentEvents).toHaveLength(2);

    // 其他事件超过上限时只保留最新 MAX_RECENT_EVENTS 条
    for (let i = 0; i < MAX_RECENT_EVENTS + 5; i += 1) {
      expect(
        apply(
          event(70 + i, 70 + i, {
            kind: 'pendingFilesCount',
            count: i,
          }),
        ),
      ).toBe(true);
    }
    state = useWorkspaceProjection.getState();
    expect(state.recentEvents).toHaveLength(MAX_RECENT_EVENTS);
    expect(state.recentEvents[state.recentEvents.length - 1].summary).toBe('pendingFilesCount: 54');

    state.reset();
    expect(useWorkspaceProjection.getState().recentEvents).toEqual([]);
  });

  it('WorkspaceChanged 事件以权威快照重建投影', () => {
    const store = useWorkspaceProjection.getState();
    store.applySnapshot(snapshot(1, 1, [fileSnapshot('a')]));
    expect(
      store.applyEvent(
        event(2, 2, {
          kind: 'workspaceChanged',
          snapshot: snapshot(2, 2, [fileSnapshot('a', { visibleLen: 3 }), fileSnapshot('b')]),
        }),
      ),
    ).toBe(true);
    const state = useWorkspaceProjection.getState();
    expect(state.workspaceRevision).toBe(2);
    expect(state.eventSequence).toBe(2);
    expect(selectProjectedFiles(state).map((f) => f.fileId)).toEqual(['a', 'b']);
    expect(state.files.a.visibleLen).toBe(3);
  });
});
