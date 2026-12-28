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
