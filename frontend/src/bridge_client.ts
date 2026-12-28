/**
 * 类型化 RPC 桥接适配层。
 *
 * 所有业务请求经单一 `RpcClient`（WebSocket `/rpc`）与生成的 `loglayer-protocol`
 * 类型完成；本模块保留现有 hooks/组件使用的函数与信号外表面，避免 UI 交互回归。
 * 事件同时写入 `useWorkspaceProjection`（服务端快照 + 事件单一投影）。
 */

import { logger } from './utils/logger';
import { authWebSocketUrl } from './utils/auth';
import {
  RpcClient,
  RpcClientError,
  type RpcCallOptions,
  type RpcConnectionState,
} from './rpc/client';
import { useWorkspaceProjection } from './store/workspaceProjection';
import type { FileBridgeAPI, LayerRegistryEntry, LogLayer } from './types';
import type {
  BookmarkEntry,
  ConversionOperationDto,
  DisplayLayout,
  DisplayRow,
  ExportFormat,
  FileSnapshot,
  LayerDto,
  RpcCommand,
  RpcErrorCode,
  RpcEvent,
  RpcResult,
  SearchConfigDto,
  TextInspectionDto,
  WorkspaceConfigDto,
} from './generated/rpc';
import {
  normalizeConversionOperation,
  normalizeOpenFileResult,
  normalizeStartConversionResult,
  normalizeTextInspection,
  type ConversionOperation,
  type EncodingOption,
  type OpenFileDetailedResult,
  type StartConversionResult,
  type TextInspection as UiTextInspection,
} from './utils/invalidLogFile';

export type ConnectionState = RpcConnectionState;

export interface ConnectionStateListener {
  onStateChange?: (state: ConnectionState) => void;
  onError?: (error: string) => void;
}

// ---------------------------------------------------------------------------
// RPC 单例与连接
// ---------------------------------------------------------------------------

function buildRpcUrl(): string {
  const isDev = typeof window !== 'undefined' && window.location.port === '3000';
  const base =
    typeof window === 'undefined'
      ? 'http://127.0.0.1:12345'
      : isDev
        ? 'http://127.0.0.1:12345'
        : `${window.location.protocol}//${window.location.host}`;
  return authWebSocketUrl(`${base.replace(/^http/, 'ws')}/rpc`);
}

let rpcClient: RpcClient | null = null;
let protocolSubscription: Promise<void> | null = null;
let subscribed = false;

export function getRpcClient(): RpcClient {
  if (!rpcClient) {
    rpcClient = new RpcClient({ url: buildRpcUrl() });
    rpcClient.onConnectionState((state) => {
      if (state !== 'connected') resetProtocolSubscription();
    });
  }
  return rpcClient;
}

function resetProtocolSubscription(): void {
  subscribed = false;
  protocolSubscription = null;
}

/**
 * 保证当前连接已建立订阅并应用快照后再发送业务命令：
 * 避免首次/重连期间命令产生的 fileLoaded 等事件在订阅建立前丢失。
 */
function ensureProtocolSubscription(client: RpcClient): Promise<void> {
  if (subscribed && client.state === 'connected') return Promise.resolve();
  if (protocolSubscription) return protocolSubscription;
  protocolSubscription = (async () => {
    const snapshot = await client.subscribe();
    useWorkspaceProjection.getState().applySnapshot(snapshot);
    subscribed = true;
  })().finally(() => {
    protocolSubscription = null;
  });
  return protocolSubscription;
}

/** 测试辅助：重置单例（不修改存储/URL）。 */
export function resetRpcClientForTests(): void {
  if (rpcClient) rpcClient.close();
  rpcClient = null;
  resetProtocolSubscription();
  fileBridge = null;
  initPromise = null;
}

async function callAndPick<K extends RpcResult['kind']>(
  command: RpcCommand,
  kind: K,
  options?: RpcCallOptions,
): Promise<Extract<RpcResult, { kind: K }>> {
  const client = getRpcClient();
  await ensureProtocolSubscription(client);
  const result = await client.call(command, options);
  if (result.kind !== kind) {
    throw new RpcClientError('protocol_error', `expected ${kind} result, got ${result.kind}`, {
      method: command.kind,
    });
  }
  return result as Extract<RpcResult, { kind: K }>;
}

function isSilentError(error: unknown): boolean {
  return (
    (error instanceof RpcClientError && (error.isCancelled || error.isStale)) ||
    (error instanceof DOMException && error.name === 'AbortError')
  );
}

// ---------------------------------------------------------------------------
// 载荷转换
// ---------------------------------------------------------------------------

function isRecord(value: unknown): value is Record<string, unknown> {
  return !!value && typeof value === 'object' && !Array.isArray(value);
}

function toLayerDto(raw: unknown): LayerDto {
  const layer = isRecord(raw) ? raw : {};
  const config = isRecord(layer.config) ? layer.config : {};
  return {
    id: typeof layer.id === 'string' ? layer.id : '',
    type: typeof layer.type === 'string' ? layer.type : 'FILTER',
    name: typeof layer.name === 'string' ? layer.name : '',
    enabled: layer.enabled !== false,
    isLocked: typeof layer.isLocked === 'boolean' ? layer.isLocked : null,
    isCollapsed: typeof layer.isCollapsed === 'boolean' ? layer.isCollapsed : null,
    isSystemManaged: typeof layer.isSystemManaged === 'boolean' ? layer.isSystemManaged : null,
    groupId: typeof layer.groupId === 'string' ? layer.groupId : null,
    config: config as LayerDto['config'],
  };
}

function toLayerList(layers: unknown): LayerDto[] {
  return Array.isArray(layers) ? layers.map(toLayerDto) : [];
}

function toSearchDto(raw: unknown): SearchConfigDto | null {
  if (!isRecord(raw)) return null;
  if (typeof raw.query !== 'string' || raw.query.length === 0) return null;
  return {
    query: raw.query,
    regex: raw.regex === true,
    caseSensitive: raw.caseSensitive === true,
    wholeWord: raw.wholeWord === true,
    mode: raw.mode === 'filter' ? 'filter' : 'highlight',
    includeHidden: raw.includeHidden === true,
  };
}

function bookmarksToRecord(entries: BookmarkEntry[]): Record<number, string> {
  const record: Record<number, string> = {};
  for (const entry of entries) record[entry.lineIndex] = entry.comment;
  return record;
}

function toExportFormat(format: string): ExportFormat {
  const lower = format.toLowerCase();
  if (lower === 'json') return 'json';
  if (lower === 'csv') return 'csv';
  return 'txt';
}

function fileLoadedInfo(file: FileSnapshot, localPath?: string | null) {
  return {
    name: file.name,
    size: file.size,
    lineCount: file.lineCount,
    path: localPath ?? undefined,
    encoding: file.encoding,
    encodingLabel: file.encodingLabel,
    encodingSource: file.encodingSource,
    jsonLines: file.jsonLines,
    jsonFieldPaths: file.jsonFieldPaths,
    jsonFieldValues: file.jsonFieldValues,
    displayLayout: file.displayLayout,
    isConverted: Boolean(file.convertedFrom),
    convertedFrom: file.convertedFrom ?? undefined,
  };
}

function mapDetailedErrorCode(code?: RpcErrorCode): string | null {
  switch (code) {
    case 'invalid_text_file':
      return 'invalid_text_file';
    case 'encoding_mismatch':
      return 'encoding_mismatch';
    case 'binary_file':
      return 'binary_file';
    default:
      return null;
  }
}

function toConversionDto(operation: ConversionOperationDto | null): ConversionOperation | null {
  if (!operation) return null;
  return normalizeConversionOperation(operation);
}

function toInspection(value: TextInspectionDto): UiTextInspection | null {
  return normalizeTextInspection(value);
}

function toWorkspaceConfigDto(config: WorkspaceConfig): WorkspaceConfigDto {
  return {
    version: typeof config.version === 'number' ? config.version : 2,
    lastModified: typeof config.lastModified === 'string' ? config.lastModified : '',
    files: (Array.isArray(config.files) ? config.files : []).map((file) => ({
      path: file.path,
      name: file.name,
      size: typeof file.size === 'number' ? file.size : 0,
      layers: toLayerList(file.layers),
      wasOpen: file.wasOpen === undefined ? true : file.wasOpen,
    })),
    activeFilePath: config.activeFilePath ?? null,
    layers: config.layers ? toLayerList(config.layers) : null,
    layout: config.layout ?? null,
  };
}

function fromWorkspaceConfigDto(config: WorkspaceConfigDto): WorkspaceConfig {
  return {
    version: config.version,
    lastModified: config.lastModified,
    files: config.files.map((file) => ({
      path: file.path,
      name: file.name,
      size: file.size,
      layers: file.layers as unknown as LogLayer[],
      wasOpen: file.wasOpen ?? undefined,
    })),
    activeFilePath: config.activeFilePath ?? undefined,
    layers: config.layers ? (config.layers as unknown as LogLayer[]) : undefined,
    layout: config.layout ?? undefined,
  };
}

// ---------------------------------------------------------------------------
// 兼容信号与桥接实例
// ---------------------------------------------------------------------------

class Signal {
  private callbacks = new Set<(...args: any[]) => void>();

  connect(cb: (...args: any[]) => void): void {
    this.callbacks.add(cb);
  }

  disconnect(cb: (...args: any[]) => void): void {
    this.callbacks.delete(cb);
  }

  emit(...args: any[]): void {
    for (const cb of Array.from(this.callbacks)) cb(...args);
  }
}

class TypedBridge implements FileBridgeAPI {
  reconnected = new Signal();
  fileLoaded = new Signal();
  fileWatchUpdated = new Signal();
  pipelineFinished = new Signal();
  statsFinished = new Signal();
  operationStarted = new Signal();
  operationProgress = new Signal();
  operationError = new Signal();
  operationStatusChanged = new Signal();
  pendingFilesCount = new Signal();
  workspaceOpened = new Signal();
  frontendReady = new Signal();

  private connectionState: ConnectionState = 'disconnected';
  private stateListeners = new Set<(state: ConnectionState) => void>();
  private reconnectEmitPromise: Promise<void> | null = null;

  constructor(private readonly client: RpcClient = getRpcClient()) {
    this.client.onEvent((event) => {
      useWorkspaceProjection.getState().applyEvent(event);
      this.dispatchEvent(event);
    });
    this.client.onConnectionState((state) => {
      this.connectionState = state;
      if (state === 'connected') {
        void ensureProtocolSubscription(this.client).catch((error) => {
          if (!isSilentError(error)) logger.debug('Bridge', 'subscribe failed:', error);
        });
      } else {
        resetProtocolSubscription();
      }
      for (const listener of this.stateListeners) listener(state);
    });
    this.client.onReconnected(() => {
      void this.handleReconnected();
    });
    // 启动建连（与旧 WebBridge 构造即连接一致）；失败由 RpcClient 自动重试。
    void this.client.connect().catch(() => {});
  }

  private async handleReconnected(): Promise<void> {
    if (this.reconnectEmitPromise) return this.reconnectEmitPromise;
    this.reconnectEmitPromise = (async () => {
      try {
        await ensureProtocolSubscription(this.client);
        this.reconnected.emit();
      } catch (error) {
        if (!isSilentError(error)) {
          logger.error('Bridge', 'reconnect resubscribe failed:', error);
        }
      } finally {
        this.reconnectEmitPromise = null;
      }
    })();
    return this.reconnectEmitPromise;
  }

  private dispatchEvent(event: RpcEvent): void {
    const kind = event.event;
    switch (kind.kind) {
      case 'fileLoaded':
        this.fileLoaded.emit(kind.file.fileId, fileLoadedInfo(kind.file, kind.localPath));
        break;
      case 'pipelineFinished':
        if (kind.displayLayout) {
          this.pipelineFinished.emit(
            kind.fileId,
            kind.visibleLen,
            kind.matchCount,
            kind.displayLayout,
          );
        } else {
          this.pipelineFinished.emit(kind.fileId, kind.visibleLen, kind.matchCount);
        }
        break;
      case 'statsFinished':
        this.statsFinished.emit(kind.fileId, JSON.stringify(kind.stats));
        break;
      case 'operationStarted':
        this.operationStarted.emit(kind.fileId, kind.operation);
        break;
      case 'operationProgress':
        this.operationProgress.emit(kind.fileId, kind.operation, kind.percent);
        break;
      case 'operationError':
        this.operationError.emit(kind.fileId, kind.operation, kind.error.message);
        break;
      case 'operationStatusChanged':
        this.operationStatusChanged.emit(kind.fileId, kind.status, kind.percent);
        break;
      case 'fileWatchUpdated':
        this.fileWatchUpdated.emit(kind.status);
        break;
      case 'pendingFilesCount':
        this.pendingFilesCount.emit(kind.count);
        break;
      case 'workspaceOpened':
        this.workspaceOpened.emit(kind.localPath ?? kind.workspace.name);
        break;
      case 'fileClosed':
      case 'bookmarksChanged':
      case 'workspaceChanged':
        break;
    }
  }

  getConnectionState(): ConnectionState {
    return this.connectionState;
  }

  addStateListener(listener: (state: ConnectionState) => void): () => void {
    this.stateListeners.add(listener);
    return () => this.stateListeners.delete(listener);
  }

  async ready(): Promise<void> {
    try {
      await this.client.connect();
      await ensureProtocolSubscription(this.client);
      await this.client.call({ kind: 'ready' });
    } catch (error) {
      if (!isSilentError(error)) logger.debug('Bridge', 'ready failed:', error);
    }
  }
}

let fileBridge: FileBridgeAPI | null = null;
let initPromise: Promise<FileBridgeAPI | null> | null = null;

/**
 * 确保桥接实例已创建（单一静态导入）；首次创建即开始建连。
 */
export const ensureBridge = (): Promise<FileBridgeAPI | null> => {
  if (fileBridge) return Promise.resolve(fileBridge);
  if (initPromise) return initPromise;
  initPromise = Promise.resolve().then(() => {
    const bridge = new TypedBridge();
    fileBridge = bridge as unknown as FileBridgeAPI;
    window.fileBridge = fileBridge;
    return fileBridge;
  });
  return initPromise;
};

export const initBridge = ensureBridge;

function emitSyncError(fileId: string, operation: string, message: string): void {
  if (fileBridge) {
    (fileBridge as unknown as TypedBridge).operationError.emit(fileId, operation, message);
  }
}

// ---------------------------------------------------------------------------
// 导出函数（保持现有调用方契约）
// ---------------------------------------------------------------------------

export async function readProcessedLines(
  fileId: string,
  start: number,
  count: number,
  sessionId?: string,
  revision?: number,
): Promise<any[]> {
  try {
    const result = await callAndPick(
      {
        kind: 'read_visible_lines',
        fileId,
        startLine: start,
        count,
        sessionId: sessionId ?? null,
        revision: revision ?? null,
      },
      'visible_lines',
    );
    return result.lines.rows.map((row) => {
      if (!row) return null;
      const mapped: Record<string, unknown> = { index: row.index, content: row.content };
      if (Array.isArray(row.segments)) mapped.segments = row.segments;
      if (row.rowStyle) mapped.rowStyle = row.rowStyle;
      return mapped;
    });
  } catch (error) {
    if (!isSilentError(error)) logger.error('Bridge', 'Failed to read processed lines:', error);
    return [];
  }
}

export interface ReadDisplayRowsResult {
  rows: Array<DisplayRow | null>;
  sessionId: string;
  revision: number;
  layout: DisplayLayout;
}

/**
 * 按显示行窗口读取日志（可见行 + 展开的隐藏上下文行 + 前导折叠占位行）。
 * 失败/过期返回 null（调用方不得标记该区间已拉取，允许重试）。
 */
export async function readDisplayRows(
  fileId: string,
  startRow: number,
  count: number,
  sessionId?: string,
  revision?: number,
  layoutRevision?: number,
): Promise<ReadDisplayRowsResult | null> {
  try {
    const result = await callAndPick(
      {
        kind: 'read_display_rows',
        fileId,
        startRow,
        count,
        sessionId: sessionId ?? null,
        revision: revision ?? null,
        layoutRevision: layoutRevision ?? null,
      },
      'display_rows',
    );
    return result.lines;
  } catch (error) {
    // 布局/视图版本过期时，用不带版本过滤的条件回读一次最新布局窗口，
    // 让上层通过响应 layout 校正修订号，避免永久空白。
    if (error instanceof RpcClientError && error.isStale) {
      try {
        const fresh = await callAndPick(
          {
            kind: 'read_display_rows',
            fileId,
            startRow,
            count,
            sessionId: null,
            revision: null,
            layoutRevision: null,
          },
          'display_rows',
        );
        return fresh.lines;
      } catch (retryError) {
        if (!isSilentError(retryError)) {
          logger.error('Bridge', 'Failed to resync display rows:', retryError);
        }
        return null;
      }
    }
    if (!isSilentError(error)) logger.error('Bridge', 'Failed to read display rows:', error);
    return null;
  }
}

export async function setHiddenRunExpanded(
  fileId: string,
  runStart: number,
  expanded: boolean,
): Promise<DisplayLayout | null> {
  try {
    const result = await callAndPick(
      { kind: 'set_hidden_run_expanded', fileId, runStart, expanded },
      'display_layout',
    );
    return result.layout;
  } catch (error) {
    if (!isSilentError(error)) logger.error('Bridge', 'setHiddenRunExpanded error:', error);
    return null;
  }
}

export async function collapseAllHiddenRuns(fileId: string): Promise<DisplayLayout | null> {
  try {
    const result = await callAndPick(
      { kind: 'collapse_all_hidden_runs', fileId },
      'display_layout',
    );
    return result.layout;
  } catch (error) {
    if (!isSilentError(error)) logger.error('Bridge', 'collapseAllHiddenRuns error:', error);
    return null;
  }
}

export interface RevealPhysicalLineResult {
  displayIndex: number;
  layout: DisplayLayout;
}

export async function revealPhysicalLine(
  fileId: string,
  physicalIndex: number,
): Promise<RevealPhysicalLineResult | null> {
  try {
    const result = await callAndPick(
      { kind: 'reveal_physical_line', fileId, physicalIndex },
      'reveal_line',
    );
    return { displayIndex: result.displayIndex, layout: result.layout };
  } catch (error) {
    if (!isSilentError(error)) logger.error('Bridge', 'revealPhysicalLine error:', error);
    return null;
  }
}

export function syncAll(
  fileId: string,
  layers: any[],
  search: any,
  signal?: AbortSignal,
): AbortController {
  const controller = new AbortController();
  const effectiveSignal = signal ?? controller.signal;
  void callAndPick(
    {
      kind: 'apply_view',
      fileId,
      layers: toLayerList(layers),
      search: toSearchDto(search),
    },
    'ack',
    { signal: effectiveSignal },
  ).catch((error: unknown) => {
    if (isSilentError(error)) return;
    // 打开/重开大文件时前端可能先于宿主提交发出首次同步；宿主返回 not_found 时静默跳过，
    // 待 fileLoaded 更新行数后由 effect 重新触发同步。
    if (error instanceof RpcClientError && error.code === 'not_found') {
      logger.debug('Bridge', 'syncAll skipped (file not open yet):', error);
      return;
    }
    const message = error instanceof Error ? error.message : String(error);
    emitSyncError(fileId, search ? 'searching' : 'filtering', message);
    logger.error('Bridge', 'syncAll error:', error);
  });
  return controller;
}

export async function syncDecorations(fileId: string, layers: any[]): Promise<void> {
  try {
    await callAndPick({ kind: 'set_decorations', fileId, layers: toLayerList(layers) }, 'ack');
  } catch (error) {
    if (!isSilentError(error)) logger.error('Bridge', 'syncDecorations error:', error);
  }
}

export async function searchRipgrep(
  fileId: string,
  query: string,
  regex: boolean = false,
  caseSensitive: boolean = false,
  wholeWord: boolean = false,
  mode: 'highlight' | 'filter' = 'highlight',
): Promise<boolean> {
  try {
    const result = await callAndPick(
      { kind: 'search', fileId, query, regex, caseSensitive, wholeWord, mode },
      'ack',
    );
    return result.ok;
  } catch (error) {
    if (!isSilentError(error)) logger.error('Bridge', 'searchRipgrep error:', error);
    return false;
  }
}

export async function getSearchMatchIndex(fileId: string, rank: number): Promise<number> {
  try {
    const result = await callAndPick(
      { kind: 'get_search_match_index', fileId, rank },
      'search_match_index',
    );
    return result.visualIndex;
  } catch {
    return -1;
  }
}

export async function getNearestSearchRank(
  fileId: string,
  currentIndex: number,
  direction: 'next' | 'prev',
): Promise<number> {
  try {
    const result = await callAndPick(
      { kind: 'get_nearest_search_rank', fileId, currentIndex, direction },
      'search_rank',
    );
    return result.rank;
  } catch {
    return -1;
  }
}

export async function getSearchMatchPhysical(fileId: string, rank: number): Promise<number> {
  try {
    const result = await callAndPick(
      { kind: 'get_search_match_physical', fileId, rank },
      'search_match_physical',
    );
    return result.physicalIndex;
  } catch {
    return -1;
  }
}

export async function getNearestSearchRankAtPhysical(
  fileId: string,
  physicalIndex: number,
  direction: 'next' | 'prev',
): Promise<number> {
  try {
    const result = await callAndPick(
      { kind: 'get_nearest_search_rank_at_physical', fileId, physicalIndex, direction },
      'search_rank',
    );
    return result.rank;
  } catch {
    return -1;
  }
}

export async function getLayerRegistry(): Promise<LayerRegistryEntry[]> {
  try {
    const result = await callAndPick({ kind: 'get_layer_registry' }, 'registry');
    return result.entries as unknown as LayerRegistryEntry[];
  } catch (error) {
    if (!isSilentError(error)) logger.error('Bridge', 'getLayerRegistry error:', error);
    return [];
  }
}

export async function reloadPlugins(): Promise<boolean> {
  try {
    const result = await callAndPick({ kind: 'reload_plugins' }, 'ack');
    return result.ok;
  } catch {
    return false;
  }
}

export async function getPlatformInfo(): Promise<string> {
  try {
    const result = await callAndPick({ kind: 'get_platform' }, 'platform');
    return result.platform;
  } catch {
    return 'Unknown';
  }
}

export async function getLogLevelStats(fileId: string): Promise<Record<string, number>> {
  try {
    const result = await callAndPick({ kind: 'get_log_level_stats', fileId }, 'log_level_stats');
    return { ...result.stats };
  } catch (error) {
    if (!isSilentError(error)) logger.error('Bridge', 'get_log_level_stats error:', error);
    return {};
  }
}

export interface CacheConfig {
  cacheSizeMB: number;
  totalBytes: number;
  fileCount: number;
}

export interface WorkerConfig {
  maxWorkers: number;
  cpuCount: number;
}

export async function getWorkerConfig(): Promise<WorkerConfig | null> {
  try {
    const result = await callAndPick({ kind: 'get_worker_config' }, 'worker_config');
    return {
      maxWorkers: result.config.maxWorkers,
      cpuCount: result.config.cpuCount,
    };
  } catch (error) {
    if (!isSilentError(error)) logger.error('Bridge', 'get_worker_config error:', error);
    return null;
  }
}

export async function setWorkerConfig(maxWorkers: number): Promise<boolean> {
  try {
    const result = await callAndPick({ kind: 'set_worker_config', maxWorkers }, 'ack');
    return result.ok;
  } catch (error) {
    if (!isSilentError(error)) logger.error('Bridge', 'set_worker_config error:', error);
    return false;
  }
}

export async function getCacheConfig(): Promise<CacheConfig | null> {
  try {
    const result = await callAndPick({ kind: 'get_cache_config' }, 'cache_config');
    return {
      cacheSizeMB: result.config.cacheSizeMb,
      totalBytes: result.config.totalBytes,
      fileCount: result.config.fileCount,
    };
  } catch (error) {
    if (!isSilentError(error)) logger.error('Bridge', 'get_cache_config error:', error);
    return null;
  }
}

export async function setCacheConfig(cacheSizeMB: number): Promise<boolean> {
  try {
    const result = await callAndPick({ kind: 'set_cache_config', cacheSizeMb: cacheSizeMB }, 'ack');
    return result.ok;
  } catch (error) {
    if (!isSilentError(error)) logger.error('Bridge', 'set_cache_config error:', error);
    return false;
  }
}

export async function clearCache(): Promise<boolean> {
  try {
    const result = await callAndPick({ kind: 'clear_cache' }, 'ack');
    return result.ok;
  } catch (error) {
    if (!isSilentError(error)) logger.error('Bridge', 'clear_cache error:', error);
    return false;
  }
}

export function signalReady(): void {
  if (fileBridge) void fileBridge.ready();
}

export interface WorkspaceSearchMatch {
  line: number;
  content: string;
}

export interface WorkspaceSearchFile {
  path: string;
  name: string;
  matches: WorkspaceSearchMatch[];
}

export interface WorkspaceSearchResult {
  root?: string;
  query?: string;
  files: WorkspaceSearchFile[];
  total: number;
  truncated: boolean;
  durationMs?: number;
  error?: string;
}

export interface WorkspaceSearchOptions {
  regex?: boolean;
  caseSensitive?: boolean;
  wholeWord?: boolean;
  maxResults?: number;
  signal?: AbortSignal;
}

export async function searchWorkspace(
  root: string,
  query: string,
  options: WorkspaceSearchOptions = {},
): Promise<WorkspaceSearchResult> {
  try {
    const result = await callAndPick(
      {
        kind: 'search_workspace',
        root,
        query,
        regex: options.regex ?? false,
        caseSensitive: options.caseSensitive ?? false,
        wholeWord: options.wholeWord ?? false,
        maxResults: options.maxResults ?? 1000,
      },
      'workspace_search',
      { signal: options.signal },
    );
    return {
      root: result.result.root ?? undefined,
      query: result.result.query ?? undefined,
      files: result.result.files.map((file) => ({
        path: file.path,
        name: file.name,
        matches: file.matches.map((match) => ({ line: match.line, content: match.content })),
      })),
      total: result.result.total,
      truncated: result.result.truncated,
      durationMs: result.result.durationMs ?? undefined,
      error: result.result.error ?? undefined,
    };
  } catch (error) {
    if (isSilentError(error)) return { files: [], total: 0, truncated: false, error: '' };
    return { files: [], total: 0, truncated: false, error: `工作区搜索失败: ${error}` };
  }
}

export interface ExportVisibleContentResult {
  content?: string;
  filename?: string;
  truncated?: boolean;
  lineCount?: number;
  format?: string;
  error?: string;
}

export async function exportVisibleContent(
  fileId: string,
  format: 'txt' | 'json' | 'csv',
  includeLineNumbers = true,
): Promise<ExportVisibleContentResult> {
  try {
    const result = await callAndPick(
      {
        kind: 'export_visible_content',
        fileId,
        format: toExportFormat(format),
        includeLineNumbers,
      },
      'export_content',
    );
    return {
      content: result.export.content,
      filename: result.export.filename,
      truncated: result.export.truncated,
      lineCount: result.export.lineCount,
      format: result.export.format,
    };
  } catch (error) {
    const raw = error instanceof Error ? error.message : String(error);
    const detail = raw.includes('file_view_unavailable')
      ? '源文件已发生变化，请等待刷新或重新打开后重试'
      : raw;
    return { error: `导出失败: ${detail}` };
  }
}

export async function getSearchMatchesRange(
  fileId: string,
  startRank: number,
  count: number,
): Promise<number[]> {
  try {
    const result = await callAndPick(
      { kind: 'get_search_matches_range', fileId, startRank, count },
      'search_ranks',
    );
    return result.ranks;
  } catch {
    return [];
  }
}

export interface SearchResultPageRow {
  rank: number;
  visualIndex: number;
  content: string;
  hidden: boolean;
}

export async function getSearchResultsPage(
  fileId: string,
  startRank: number,
  count: number,
): Promise<SearchResultPageRow[]> {
  try {
    const result = await callAndPick(
      { kind: 'get_search_results_page', fileId, startRank, count },
      'search_page',
    );
    return result.rows;
  } catch (error) {
    if (!isSilentError(error)) logger.error('Bridge', 'getSearchResultsPage error:', error);
    return [];
  }
}

export async function openFile(fileId: string, path: string): Promise<boolean> {
  try {
    await callAndPick({ kind: 'open_file', fileId, path, encoding: null }, 'file_info');
    return true;
  } catch (error) {
    if (!isSilentError(error)) logger.debug('Bridge', 'open_file failed:', error);
    return false;
  }
}

export async function openFileDetailed(
  fileId: string,
  path: string,
  encoding?: string,
): Promise<OpenFileDetailedResult> {
  try {
    await callAndPick({ kind: 'open_file', fileId, path, encoding: encoding ?? null }, 'file_info');
    return { ok: true };
  } catch (error) {
    if (error instanceof RpcClientError) {
      const code = mapDetailedErrorCode(error.code);
      if (code) {
        const inspection = error.inspection ? toInspection(error.inspection) : null;
        return {
          ok: false,
          code,
          status: inspection?.status,
          inspection: inspection ?? undefined,
        };
      }
      if (isSilentError(error) || error.code === 'invalid_input' || error.code === 'not_found') {
        return { ok: false, code: 'open_failed' };
      }
    }
    throw error;
  }
}

export async function getOpenFileIds(): Promise<string[] | null> {
  try {
    const result = await callAndPick({ kind: 'list_open_files' }, 'open_files');
    return result.fileIds;
  } catch (error) {
    if (!isSilentError(error)) logger.error('Bridge', 'get_open_file_ids error:', error);
    return null;
  }
}

export async function setFileEncoding(fileId: string, encoding: string): Promise<boolean> {
  try {
    const result = await callAndPick({ kind: 'set_file_encoding', fileId, encoding }, 'ack');
    return result.ok;
  } catch (error) {
    if (!isSilentError(error)) logger.error('Bridge', 'setFileEncoding error:', error);
    return false;
  }
}

export async function setFileEncodingDetailed(
  fileId: string,
  encoding: string,
): Promise<OpenFileDetailedResult> {
  try {
    const result = await callAndPick({ kind: 'set_file_encoding', fileId, encoding }, 'ack');
    return { ok: result.ok };
  } catch (error) {
    if (error instanceof RpcClientError) {
      const code = mapDetailedErrorCode(error.code);
      if (code) {
        const inspection = error.inspection ? toInspection(error.inspection) : null;
        return {
          ok: false,
          code,
          status: inspection?.status,
          inspection: inspection ?? undefined,
        };
      }
      if (error.code === 'not_found') return { ok: false, code: 'file_not_found' };
      if (error.code === 'invalid_input') return { ok: false, code: 'unsupported_encoding' };
      if (isSilentError(error)) return { ok: false, code: 'cancelled' };
    }
    throw error;
  }
}

export async function inspectTextFile(path: string, encoding?: string): Promise<UiTextInspection> {
  const result = await callAndPick(
    { kind: 'inspect_text_file', path, encoding: encoding ?? null },
    'text_inspection',
  );
  const normalized = normalizeTextInspection(result.inspection);
  if (!normalized) {
    throw new RpcClientError('protocol_error', 'invalid text inspection response', {
      method: 'inspect_text_file',
    });
  }
  return normalized;
}

export async function fetchEncodings(): Promise<EncodingOption[]> {
  const result = await callAndPick({ kind: 'get_encodings' }, 'encoding_options');
  return result.encodings;
}

export async function startInvalidLogConversion(
  path: string,
  inspection: UiTextInspection,
  policyId: string,
): Promise<StartConversionResult> {
  if (!inspection.snapshot) {
    return { ok: false, code: 'invalid_snapshot' };
  }
  try {
    const result = await callAndPick(
      {
        kind: 'convert_invalid_log',
        path,
        encoding: inspection.encoding,
        policyId,
        snapshot: {
          path: inspection.snapshot.path,
          device: inspection.snapshot.device,
          inode: inspection.snapshot.inode,
          size: inspection.snapshot.size,
          mtimeMs: inspection.snapshot.mtimeMs,
          cutoffByte: inspection.snapshot.cutoffByte,
          sha256: inspection.snapshot.sha256,
        },
      },
      'conversion_started',
    );
    return normalizeStartConversionResult({ ok: true, operation: result.operation });
  } catch (error) {
    if (error instanceof RpcClientError) {
      const code =
        error.context?.code ??
        (error.code === 'unauthorized'
          ? 'read_only'
          : error.code === 'unavailable'
            ? 'unavailable'
            : 'start_failed');
      return { ok: false, code, status: error.context?.status };
    }
    throw error;
  }
}

export async function getInvalidLogConversion(operationId: string): Promise<ConversionOperation> {
  const result = await callAndPick(
    { kind: 'get_invalid_log_conversion', operationId },
    'conversion_operation',
  );
  const operation = toConversionDto(result.operation);
  if (!operation) {
    throw new RpcClientError('protocol_error', 'conversion operation not found', {
      method: 'get_invalid_log_conversion',
    });
  }
  return operation;
}

export async function cancelInvalidLogConversion(
  operationId: string,
): Promise<ConversionOperation | null> {
  try {
    const result = await callAndPick(
      { kind: 'cancel_invalid_log_conversion', operationId },
      'conversion_operation',
    );
    return toConversionDto(result.operation);
  } catch (error) {
    if (error instanceof RpcClientError && error.code === 'not_found') return null;
    throw error;
  }
}

export async function closeFile(fileId: string): Promise<void> {
  await callAndPick({ kind: 'close_file', fileId }, 'ack');
}

export async function selectFiles(): Promise<string[]> {
  try {
    const result = await callAndPick({ kind: 'select_files' }, 'selected_files');
    return result.paths;
  } catch {
    return [];
  }
}

export async function selectFolder(): Promise<string> {
  try {
    const result = await callAndPick({ kind: 'select_folder' }, 'folder_selection');
    return result.path;
  } catch {
    return '';
  }
}

export async function hasNativeDialogs(): Promise<boolean> {
  try {
    const result = await callAndPick({ kind: 'has_native_dialogs' }, 'platform');
    return result.nativeDialogs;
  } catch {
    return false;
  }
}

export async function listLogsInFolder(folderPath: string): Promise<any[]> {
  try {
    const result = await callAndPick(
      { kind: 'list_logs_in_folder', path: folderPath },
      'folder_files',
    );
    return result.files;
  } catch {
    return [];
  }
}

export async function listDirectory(folderPath: string): Promise<any[]> {
  try {
    return await listDirectoryRpc(folderPath);
  } catch {
    return [];
  }
}

/** 目录枚举（失败抛出 RpcClientError，供路径选择器显示错误）。 */
export async function listDirectoryRpc(folderPath: string): Promise<any[]> {
  const result = await callAndPick(
    { kind: 'list_directory', path: folderPath },
    'directory_entries',
  );
  return result.entries;
}

export interface WorkspaceConfigFile {
  path: string;
  name: string;
  size: number;
  layers: any[];
  wasOpen?: boolean;
}

export interface WorkspaceConfig {
  version: number;
  lastModified: string;
  files?: WorkspaceConfigFile[];
  activeFilePath?: string | null;
  layers?: any[];
  layout?: string;
}

export async function saveWorkspaceConfig(
  folderPath: string,
  config: WorkspaceConfig,
): Promise<boolean> {
  try {
    const result = await callAndPick(
      { kind: 'save_workspace_config', folderPath, config: toWorkspaceConfigDto(config) },
      'ack',
    );
    return result.ok;
  } catch (error) {
    if (!isSilentError(error)) logger.error('Bridge', 'save_workspace_config error:', error);
    return false;
  }
}

export async function loadWorkspaceConfig(folderPath: string): Promise<WorkspaceConfig | null> {
  try {
    const result = await callAndPick(
      { kind: 'load_workspace_config', folderPath },
      'workspace_config',
    );
    return result.config ? fromWorkspaceConfigDto(result.config) : null;
  } catch (error) {
    if (!isSilentError(error)) logger.error('Bridge', 'load_workspace_config error:', error);
    return null;
  }
}

export async function getWorkspaceState(key: string, folderPath?: string): Promise<string | null> {
  try {
    const result = await callAndPick(
      { kind: 'get_workspace_state', key, folderPath: folderPath ?? null },
      'workspace_value',
    );
    return result.value ?? null;
  } catch (error) {
    if (!isSilentError(error)) logger.error('Bridge', `getWorkspaceState(${key}) error:`, error);
    return null;
  }
}

export async function putWorkspaceState(
  folderPath: string,
  key: string,
  value: string,
): Promise<boolean> {
  try {
    const result = await callAndPick(
      { kind: 'put_workspace_state', folderPath, key, value },
      'ack',
    );
    return result.ok;
  } catch (error) {
    if (!isSilentError(error)) logger.error('Bridge', `putWorkspaceState(${key}) error:`, error);
    return false;
  }
}

export async function removeWorkspaceFile(folderPath: string, path: string): Promise<boolean> {
  try {
    const result = await callAndPick({ kind: 'remove_workspace_file', folderPath, path }, 'ack');
    return result.ok;
  } catch (error) {
    if (!isSilentError(error)) logger.error('Bridge', `removeWorkspaceFile(${path}) error:`, error);
    return false;
  }
}

async function bookmarkCommand(command: RpcCommand): Promise<Record<number, string>> {
  const result = await callAndPick(command, 'bookmarks');
  return bookmarksToRecord(result.bookmarks);
}

export async function toggleBookmark(
  fileId: string,
  lineIndex: number,
): Promise<Record<number, string>> {
  try {
    return await bookmarkCommand({ kind: 'toggle_bookmark', fileId, lineIndex });
  } catch (error) {
    if (!isSilentError(error)) logger.error('Bridge', 'toggleBookmark error:', error);
    return {};
  }
}

export async function getBookmarkEntries(fileId: string): Promise<BookmarkEntry[] | null> {
  try {
    const result = await callAndPick({ kind: 'get_bookmarks', fileId }, 'bookmarks');
    return result.bookmarks;
  } catch (error) {
    if (!isSilentError(error)) logger.error('Bridge', 'getBookmarkEntries error:', error);
    return null;
  }
}

export async function getBookmarks(fileId: string): Promise<Record<number, string>> {
  try {
    return await bookmarkCommand({ kind: 'get_bookmarks', fileId });
  } catch (error) {
    if (!isSilentError(error)) logger.error('Bridge', 'getBookmarks error:', error);
    return {};
  }
}

export async function getNearestBookmarkIndex(
  fileId: string,
  currentIndex: number,
  direction: 'next' | 'prev',
): Promise<number> {
  try {
    const result = await callAndPick(
      { kind: 'get_nearest_bookmark_index', fileId, currentIndex, direction },
      'nearest_bookmark_index',
    );
    return result.visualIndex;
  } catch (error) {
    if (!isSilentError(error)) logger.error('Bridge', 'getNearestBookmarkIndex error:', error);
    return -1;
  }
}

export async function getNearestBookmarkPhysical(
  fileId: string,
  physicalIndex: number,
  direction: 'next' | 'prev',
): Promise<number> {
  try {
    const result = await callAndPick(
      { kind: 'get_nearest_bookmark_physical', fileId, physicalIndex, direction },
      'nearest_bookmark_physical',
    );
    return result.physicalIndex;
  } catch (error) {
    if (!isSilentError(error)) logger.error('Bridge', 'getNearestBookmarkPhysical error:', error);
    return -1;
  }
}

export async function clearBookmarks(fileId: string): Promise<Record<number, string>> {
  try {
    return await bookmarkCommand({ kind: 'clear_bookmarks', fileId });
  } catch (error) {
    if (!isSilentError(error)) logger.error('Bridge', 'clearBookmarks error:', error);
    return {};
  }
}

export async function updateBookmarkComment(
  fileId: string,
  lineIndex: number,
  comment: string,
): Promise<Record<number, string>> {
  try {
    return await bookmarkCommand({ kind: 'update_bookmark_comment', fileId, lineIndex, comment });
  } catch (error) {
    if (!isSilentError(error)) logger.error('Bridge', 'updateBookmarkComment error:', error);
    return {};
  }
}

export async function getLinesByIndices(
  fileId: string,
  indices: number[],
): Promise<{ index: number; text: string }[]> {
  try {
    const result = await callAndPick(
      { kind: 'get_lines_by_indices', fileId, indices },
      'lines_by_indices',
    );
    return result.rows.map((row) => ({ index: row.index, text: row.text }));
  } catch (error) {
    if (!isSilentError(error)) logger.error('Bridge', 'getLinesByIndices error:', error);
    return [];
  }
}

export async function physicalToVisualIndex(
  fileId: string,
  physicalIndex: number,
): Promise<number> {
  try {
    const result = await callAndPick(
      { kind: 'physical_to_visual_index', fileId, physicalIndex },
      'visual_index',
    );
    return result.visualIndex;
  } catch (error) {
    if (!isSilentError(error)) logger.error('Bridge', 'physicalToVisualIndex error:', error);
    return physicalIndex;
  }
}

export async function visualToPhysicalIndex(fileId: string, visualIndex: number): Promise<number> {
  try {
    const result = await callAndPick(
      { kind: 'visual_to_physical_index', fileId, visualIndex },
      'physical_index',
    );
    return result.physicalIndex;
  } catch (error) {
    if (!isSilentError(error)) logger.error('Bridge', 'visualToPhysicalIndex error:', error);
    return -1;
  }
}

// 额外类型化 RPC 入口：供仍直接调用旧 HTTP 端点的 hooks 迁移使用。
export async function checkFileWatch(
  fileId: string,
  signal?: AbortSignal,
): Promise<RpcResult & { kind: 'file_watch' }> {
  return callAndPick({ kind: 'check_file_watch', fileId }, 'file_watch', { signal });
}

export async function getUiWidgets(): Promise<unknown[]> {
  const result = await callAndPick({ kind: 'get_ui_widgets' }, 'widgets');
  return result.widgets;
}

export async function getWidgetData(typeId: string): Promise<Record<string, unknown>> {
  const result = await callAndPick({ kind: 'get_widget_data', typeId }, 'widget_data');
  return isRecord(result.data) ? result.data : {};
}

export async function getDiagnostics(): Promise<RpcResult & { kind: 'diagnostics' }> {
  return callAndPick({ kind: 'get_diagnostics' }, 'diagnostics');
}

export { RpcClientError };
