/**
 * 服务端权威工作区快照 + 事件的前端单一投影。
 *
 * 仅保存服务端已提交状态（打开文件、视图计数、书签、watch、工作区描述与操作状态）；
 * 悬浮/焦点/折叠等纯 UI 瞬时状态留在组件本地。事件按单调 sequence 与 workspaceRevision
 * 过滤，迟到/重复/旧 revision 事件不会污染投影；重连以新快照整体替换。
 */

import { create } from 'zustand';
import type {
  BookmarkEntry,
  FileSnapshot,
  FileWatchStatus,
  LayerDto,
  Principal,
  RpcEvent,
  RpcEventKind,
  SearchConfigDto,
  DisplayLayout,
  WorkspaceDescriptor,
  WorkspaceSnapshot,
} from '../generated/rpc';

export interface ProjectedFile {
  fileId: string;
  sourceId: string;
  sourceVersion: FileSnapshot['sourceVersion'];
  name: string;
  size: number;
  lineCount: number;
  visibleLen: number;
  matchCount: number;
  encoding: string;
  encodingLabel: string;
  encodingSource: string;
  jsonLines: boolean;
  jsonFieldPaths: string[];
  jsonFieldValues: Record<string, string[]>;
  layers: LayerDto[];
  search: SearchConfigDto | null;
  revision: number;
  bookmarks: BookmarkEntry[];
  displayLayout: DisplayLayout;
  watch: FileWatchStatus | null;
}

export interface ProjectedOperation {
  fileId: string;
  operation: string;
  percent: number;
  error?: string;
}

/** 诊断视图展示的最近已应用事件摘要（有界，不包含高频 operationProgress）。 */
export interface ProjectedEvent {
  sequence: number;
  workspaceRevision: number;
  summary: string;
}

export const MAX_RECENT_EVENTS = 50;

/** 将一条已通过的 RPC 事件转为简短可诊断摘要；操作进度不计入关键事件流。 */
export function summarizeRpcEvent(event: RpcEvent): string {
  const kind = event.event;
  switch (kind.kind) {
    case 'fileLoaded':
      return `fileLoaded: ${kind.file.fileId} (${kind.file.name})`;
    case 'fileClosed':
      return `fileClosed: ${kind.fileId}`;
    case 'pipelineFinished':
      return `pipelineFinished: ${kind.fileId} visible=${kind.visibleLen} matches=${kind.matchCount}`;
    case 'statsFinished':
      return `statsFinished: ${kind.fileId} layers=${Object.keys(kind.stats).length}`;
    case 'operationStarted':
      return `operationStarted: ${kind.fileId} ${kind.operation}`;
    case 'operationProgress':
      return '';
    case 'operationError':
      return `operationError: ${kind.fileId} ${kind.operation}: ${kind.error.message}`;
    case 'operationStatusChanged':
      return `operationStatusChanged: ${kind.fileId} ${kind.status} ${kind.percent}%`;
    case 'fileWatchUpdated':
      return `fileWatchUpdated: ${kind.status.fileId} ${kind.status.state}${
        kind.status.change ? ` (${kind.status.change})` : ''
      }`;
    case 'workspaceOpened':
      return `workspaceOpened: ${kind.workspace.name}`;
    case 'pendingFilesCount':
      return `pendingFilesCount: ${kind.count}`;
    case 'bookmarksChanged':
      return `bookmarksChanged: ${kind.fileId} (${kind.bookmarks.length})`;
    case 'workspaceChanged':
      return `workspaceChanged: rev=${kind.snapshot.workspaceRevision} seq=${kind.snapshot.eventSequence}`;
  }
}

function appendRecentEvent(events: ProjectedEvent[], event: RpcEvent): ProjectedEvent[] {
  const summary = summarizeRpcEvent(event);
  if (!summary) return events;
  return [
    ...events,
    { sequence: event.sequence, workspaceRevision: event.workspaceRevision, summary },
  ].slice(-MAX_RECENT_EVENTS);
}

export interface WorkspaceProjectionState {
  workspaceRevision: number;
  eventSequence: number;
  principal: Principal | null;
  workspace: WorkspaceDescriptor | null;
  files: Record<string, ProjectedFile>;
  /** 稳定展示顺序（与快照 openFiles 顺序一致）。 */
  fileOrder: string[];
  pendingCliFiles: number;
  operations: Record<string, ProjectedOperation>;
  /** 最近已应用的 RPC 事件摘要（按 sequence 升序，最多 MAX_RECENT_EVENTS 条）。 */
  recentEvents: ProjectedEvent[];
  applySnapshot: (snapshot: WorkspaceSnapshot) => void;
  /** 应用一条事件；重复/乱序/旧 revision 返回 false 且不改变状态。 */
  applyEvent: (event: RpcEvent) => boolean;
  reset: () => void;
}

export function toProjectedFile(file: FileSnapshot): ProjectedFile {
  return {
    fileId: file.fileId,
    sourceId: file.sourceId,
    sourceVersion: { ...file.sourceVersion },
    name: file.name,
    size: file.size,
    lineCount: file.lineCount,
    visibleLen: file.visibleLen,
    matchCount: file.matchCount,
    encoding: file.encoding,
    encodingLabel: file.encodingLabel,
    encodingSource: file.encodingSource,
    jsonLines: file.jsonLines,
    jsonFieldPaths: [...file.jsonFieldPaths],
    jsonFieldValues: { ...file.jsonFieldValues },
    layers: file.layers.map((layer) => ({ ...layer })),
    search: file.search ? { ...file.search } : null,
    revision: file.revision,
    bookmarks: file.bookmarks.map((bookmark) => ({ ...bookmark })),
    displayLayout: { ...file.displayLayout },
    watch: file.watch ? { ...file.watch } : null,
  };
}

function toFileMap(snapshot: WorkspaceSnapshot): {
  files: Record<string, ProjectedFile>;
  fileOrder: string[];
} {
  const files: Record<string, ProjectedFile> = {};
  const fileOrder: string[] = [];
  for (const file of snapshot.openFiles) {
    if (!files[file.fileId]) fileOrder.push(file.fileId);
    files[file.fileId] = toProjectedFile(file);
  }
  return { files, fileOrder };
}

/** 响应携带的 workspaceRevision 早于当前投影则视为迟到响应。 */
export function isResponseStale(
  state: Pick<WorkspaceProjectionState, 'workspaceRevision'>,
  responseRevision: number,
): boolean {
  return responseRevision < state.workspaceRevision;
}

export const useWorkspaceProjection = create<WorkspaceProjectionState>()((set, get) => ({
  workspaceRevision: 0,
  eventSequence: 0,
  principal: null,
  workspace: null,
  files: {},
  fileOrder: [],
  pendingCliFiles: 0,
  operations: {},
  recentEvents: [],

  applySnapshot: (snapshot) => {
    const { files, fileOrder } = toFileMap(snapshot);
    set({
      workspaceRevision: snapshot.workspaceRevision,
      eventSequence: snapshot.eventSequence,
      principal: snapshot.principal,
      workspace: snapshot.workspace ?? null,
      files,
      fileOrder,
      pendingCliFiles: snapshot.pendingCliFiles,
      operations: {},
    });
  },

  applyEvent: (event) => {
    const state = get();
    if (event.sequence <= state.eventSequence) return false;
    if (event.workspaceRevision < state.workspaceRevision) return false;

    const nextSequence = event.sequence;
    const nextRevision = Math.max(state.workspaceRevision, event.workspaceRevision);
    const kind: RpcEventKind = event.event;
    const files = { ...state.files };
    const fileOrder = [...state.fileOrder];
    const operations = { ...state.operations };
    let workspace = state.workspace;
    let pendingCliFiles = state.pendingCliFiles;
    const recentEvents = appendRecentEvent(state.recentEvents, event);
    let replacedSnapshot: WorkspaceSnapshot | null = null;

    switch (kind.kind) {
      case 'fileLoaded': {
        const projected = toProjectedFile(kind.file);
        if (!files[projected.fileId]) fileOrder.push(projected.fileId);
        files[projected.fileId] = projected;
        delete operations[projected.fileId];
        break;
      }
      case 'fileClosed': {
        delete files[kind.fileId];
        delete operations[kind.fileId];
        const index = fileOrder.indexOf(kind.fileId);
        if (index !== -1) fileOrder.splice(index, 1);
        break;
      }
      case 'pipelineFinished': {
        const existing = files[kind.fileId];
        if (existing) {
          files[kind.fileId] = {
            ...existing,
            visibleLen: kind.visibleLen,
            matchCount: kind.matchCount,
            revision: kind.revision,
            displayLayout: { ...kind.displayLayout },
          };
        }
        delete operations[kind.fileId];
        break;
      }
      case 'operationStarted': {
        operations[kind.fileId] = {
          fileId: kind.fileId,
          operation: kind.operation,
          percent: 0,
        };
        break;
      }
      case 'operationProgress': {
        const previous = operations[kind.fileId];
        operations[kind.fileId] = {
          fileId: kind.fileId,
          operation: previous?.operation ?? kind.operation,
          percent: kind.percent,
        };
        break;
      }
      case 'operationError': {
        operations[kind.fileId] = {
          fileId: kind.fileId,
          operation: kind.operation,
          percent: 0,
          error: kind.error.message,
        };
        break;
      }
      case 'operationStatusChanged': {
        const previous = operations[kind.fileId];
        if (kind.status === 'ready') {
          delete operations[kind.fileId];
        } else {
          operations[kind.fileId] = {
            fileId: kind.fileId,
            operation: previous?.operation ?? kind.status,
            percent: kind.percent,
          };
        }
        break;
      }
      case 'fileWatchUpdated': {
        const existing = files[kind.status.fileId];
        if (existing) {
          files[kind.status.fileId] = { ...existing, watch: { ...kind.status } };
        }
        break;
      }
      case 'bookmarksChanged': {
        const existing = files[kind.fileId];
        if (existing) {
          files[kind.fileId] = {
            ...existing,
            bookmarks: kind.bookmarks.map((bookmark) => ({ ...bookmark })),
          };
        }
        break;
      }
      case 'workspaceOpened': {
        workspace = { ...kind.workspace };
        break;
      }
      case 'pendingFilesCount': {
        pendingCliFiles = kind.count;
        break;
      }
      case 'workspaceChanged': {
        replacedSnapshot = kind.snapshot;
        workspace = kind.snapshot.workspace ?? null;
        pendingCliFiles = kind.snapshot.pendingCliFiles;
        break;
      }
    }

    if (replacedSnapshot) {
      const { files: snapshotFiles, fileOrder: snapshotOrder } = toFileMap(replacedSnapshot);
      set({
        workspaceRevision: Math.max(nextRevision, replacedSnapshot.workspaceRevision),
        eventSequence: Math.max(nextSequence, replacedSnapshot.eventSequence),
        principal: replacedSnapshot.principal,
        workspace: replacedSnapshot.workspace ?? null,
        files: snapshotFiles,
        fileOrder: snapshotOrder,
        pendingCliFiles: replacedSnapshot.pendingCliFiles,
        operations: {},
        recentEvents,
      });
      return true;
    }

    set({
      workspaceRevision: nextRevision,
      eventSequence: nextSequence,
      workspace,
      pendingCliFiles,
      files,
      fileOrder,
      operations,
      recentEvents,
    });
    return true;
  },

  reset: () =>
    set({
      workspaceRevision: 0,
      eventSequence: 0,
      principal: null,
      workspace: null,
      files: {},
      fileOrder: [],
      pendingCliFiles: 0,
      operations: {},
      recentEvents: [],
    }),
}));

export const selectProjectedFile =
  (fileId: string | null) =>
  (state: WorkspaceProjectionState): ProjectedFile | null =>
    fileId ? (state.files[fileId] ?? null) : null;

export const selectProjectedFiles = (state: WorkspaceProjectionState): ProjectedFile[] =>
  state.fileOrder
    .map((fileId) => state.files[fileId])
    .filter((file): file is ProjectedFile => Boolean(file));
