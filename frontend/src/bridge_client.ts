import { logger } from './utils/logger';
import { FileBridgeAPI } from './types';
import { timingLog } from './utils/timing';
import { apiFetch, authWebSocketUrl } from './utils/auth';
import {
  normalizeConversionOperation,
  normalizeEncodingOptions,
  normalizeOpenFileResult,
  normalizeStartConversionResult,
  normalizeTextInspection,
  type ConversionOperation,
  type EncodingOption,
  type OpenFileDetailedResult,
  type StartConversionResult,
  type TextInspection,
} from './utils/invalidLogFile';

// Connection state types
export type ConnectionState = 'connected' | 'connecting' | 'disconnected' | 'reconnecting';

export interface ConnectionStateListener {
  onStateChange?: (state: ConnectionState) => void;
  onError?: (error: string) => void;
}

/**
 * 全端唯一的桥接实例。
 * 负责 React 前端与 Python 后端的通信。
 * 已从 QWebChannel 迁移到 REST + WebSockets。
 */
let fileBridge: FileBridgeAPI | null = null;
let initPromise: Promise<FileBridgeAPI | null> | null = null;

// Determine backend URL
const isDev = window.location.port === '3000';
const BACKEND_URL = isDev
  ? 'http://127.0.0.1:12345'
  : `${window.location.protocol}//${window.location.host}`;
const WS_URL = BACKEND_URL.replace('http', 'ws') + '/ws';

logger.debug('Bridge', `Connecting to backend: ${BACKEND_URL}`);

export class BridgeHttpError extends Error {
  constructor(
    public readonly status: number,
    public readonly endpoint: string,
    message: string,
  ) {
    super(message);
    this.name = 'BridgeHttpError';
  }
}

export async function requestJson<T = unknown>(endpoint: string, init: RequestInit): Promise<T> {
  const res = await apiFetch(`${BACKEND_URL}/api/${endpoint}`, init);
  if (!res.ok) {
    throw new BridgeHttpError(
      res.status,
      endpoint,
      `Bridge request failed: ${endpoint} (HTTP ${res.status})`,
    );
  }
  try {
    return (await res.json()) as T;
  } catch (error) {
    // 请求被 AbortController 取消时，保留 AbortError 语义，避免被调用方误报为传输失败。
    if (error instanceof DOMException && error.name === 'AbortError') {
      throw error;
    }
    if (init.signal?.aborted) {
      throw new DOMException('The operation was aborted.', 'AbortError');
    }
    throw new BridgeHttpError(res.status, endpoint, `Bridge response is not JSON: ${endpoint}`);
  }
}

/**
 * 客户端信号模拟器 (Client-side Signal Emulator)
 */
class Signal {
  private callbacks: Array<(...args: any[]) => void> = [];
  connect(cb: (...args: any[]) => void) {
    this.callbacks.push(cb);
  }
  disconnect(cb: (...args: any[]) => void) {
    const idx = this.callbacks.indexOf(cb);
    if (idx !== -1) this.callbacks.splice(idx, 1);
  }
  emit(...args: any[]) {
    this.callbacks.forEach((cb) => cb(...args));
  }
}

/**
 * 实现 FileBridgeAPI 接口
 */
class WebBridge implements FileBridgeAPI {
  // Signals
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

  private ws: WebSocket | null = null;
  private wsOpenPromise: Promise<void>;
  private resolveWsOpen: (() => void) | null = null;

  // Connection state
  private connectionState: ConnectionState = 'disconnected';
  private stateListeners: Set<(state: ConnectionState) => void> = new Set();

  // Reconnect properties
  private retryCount = 0;
  private maxRetries = 10;
  private baseDelay = 2000;
  private reconnectTimer: number | null = null;
  private hasConnectedOnce = false;

  constructor() {
    this.wsOpenPromise = new Promise<void>((resolve) => {
      this.resolveWsOpen = resolve;
    });
    this.initWebSocket();
  }

  private initWebSocket() {
    this.setConnectionState('connecting');
    this.ws = new WebSocket(authWebSocketUrl(WS_URL));

    this.ws.onopen = () => {
      const isReconnect = this.hasConnectedOnce;
      this.hasConnectedOnce = true;
      this.setConnectionState('connected');
      this.retryCount = 0; // Reset on success
      this.resolveWsOpen?.();
      this.resolveWsOpen = null;
      // 仅重连成功触发对账恢复；首次连接由 App 初始打开流程处理。
      if (isReconnect) this.reconnected.emit();
    };

    this.ws.onerror = (event) => {
      logger.error('Bridge', 'WS error:', event);
    };

    this.ws.onmessage = (event) => {
      try {
        const { signal, args } = JSON.parse(event.data);
        if (this[signal as keyof WebBridge] instanceof Signal) {
          (this[signal as keyof WebBridge] as Signal).emit(...args);
        }
      } catch (e) {
        logger.error('Bridge', 'WS message error:', e);
      }
    };

    this.ws.onclose = () => {
      this.setConnectionState('disconnected');
      this.handleReconnect();
    };
  }

  private handleReconnect() {
    if (this.retryCount >= this.maxRetries) {
      logger.error('Bridge', 'Max reconnection attempts reached');
      return;
    }

    this.retryCount++;
    const delay = this.baseDelay * Math.pow(2, this.retryCount - 1);

    this.reconnectTimer = window.setTimeout(() => {
      this.setConnectionState('reconnecting');
      this.initWebSocket();
    }, delay);
  }

  // Connection state methods
  getConnectionState(): ConnectionState {
    return this.connectionState;
  }

  addStateListener(listener: (state: ConnectionState) => void): () => void {
    this.stateListeners.add(listener);
    return () => this.stateListeners.delete(listener);
  }

  private setConnectionState(state: ConnectionState) {
    this.connectionState = state;
    this.stateListeners.forEach((cb) => cb(state));
  }

  private async post(endpoint: string, body: any = {}, signal?: AbortSignal): Promise<any> {
    return requestJson(endpoint, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
      signal,
    });
  }

  private async get(endpoint: string, params: Record<string, any> = {}): Promise<any> {
    const query = new URLSearchParams(params).toString();
    return requestJson(`${endpoint}?${query}`, { method: 'GET' });
  }

  private async put(endpoint: string, body: any = {}): Promise<any> {
    return requestJson(endpoint, {
      method: 'PUT',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
    });
  }

  // API Methods
  async open_file(fileId: string, path: string) {
    return this.post('open_file', { file_id: fileId, file_path: path });
  }
  async get_open_file_ids(): Promise<string[]> {
    const data = await this.get('open_files');
    const ids = data && Array.isArray(data.file_ids) ? data.file_ids : [];
    return ids.filter((id: unknown): id is string => typeof id === 'string');
  }
  async set_file_encoding(fileId: string, encoding: string) {
    return this.post('set_file_encoding', { file_id: fileId, encoding });
  }
  async close_file(fileId: string) {
    return this.post('close_file', { file_id: fileId });
  }
  async select_files() {
    return JSON.stringify(await this.get('select_files'));
  }
  async select_folder() {
    return this.get('select_folder');
  }
  async has_native_dialogs() {
    return this.get('has_native_dialogs');
  }
  async list_logs_in_folder(path: string) {
    return JSON.stringify(await this.get('list_logs_in_folder', { folder_path: path }));
  }
  async list_directory(path: string) {
    return JSON.stringify(await this.get('list_directory', { folder_path: path }));
  }
  async save_workspace_config(path: string, json: string) {
    return this.post('save_workspace_config', { folder_path: path, config_json: json });
  }
  async load_workspace_config(path: string) {
    return this.get('load_workspace_config', { folder_path: path });
  }
  async get_workspace_state(key: string, folderPath?: string) {
    return this.get('workspace/state', { key, folder_path: folderPath });
  }
  async put_workspace_state(folderPath: string, key: string, value: string) {
    return this.put('workspace/state', { folder_path: folderPath, key, value });
  }
  async get_workspace_files(folderPath?: string) {
    return this.get('workspace/files', { folder_path: folderPath });
  }
  async put_workspace_files(folderPath: string, files: unknown[]) {
    return this.put('workspace/files', { folder_path: folderPath, files });
  }
  async remove_workspace_file(folderPath: string, path: string) {
    return this.post('workspace/files/remove', { folder_path: folderPath, path });
  }
  async ready() {
    // 等待 WebSocket 建立后再通知就绪，避免后端随后广播的 fileLoaded/workspaceOpened 丢失。
    await new Promise<void>((resolve) => {
      let settled = false;
      const finish = () => {
        if (settled) return;
        settled = true;
        window.clearTimeout(timer);
        resolve();
      };
      const timer = window.setTimeout(finish, 5000);
      this.wsOpenPromise.then(finish);
    });
    return this.post('ready');
  }
  async sync_layers(fileId: string, json: string) {
    return this.post('sync_layers', { file_id: fileId, layers_json: json });
  }
  async sync_decorations(fileId: string, json: string) {
    return this.post('sync_decorations', { file_id: fileId, layers_json: json });
  }
  async sync_all(fileId: string, layersJson: string, searchJson: string, signal?: AbortSignal) {
    return this.post(
      'sync_all',
      {
        file_id: fileId,
        layers_json: layersJson,
        search_json: searchJson,
      },
      signal,
    );
  }
  async read_processed_lines(
    fileId: string,
    start: number,
    count: number,
    sessionId?: string,
    revision?: number,
  ) {
    const res = await this.get('read_processed_lines', {
      file_id: fileId,
      start_line: start,
      count: count,
      ...(sessionId ? { session_id: sessionId } : {}),
      ...(revision !== undefined ? { revision } : {}),
    });
    return JSON.stringify(res);
  }
  async search_ripgrep(
    fileId: string,
    query: string,
    regex: boolean,
    caseSensitive: boolean,
    wholeWord: boolean = false,
    mode: 'highlight' | 'filter' = 'highlight',
  ) {
    return this.post('search_ripgrep', {
      file_id: fileId,
      query,
      regex,
      case_sensitive: caseSensitive,
      whole_word: wholeWord,
      mode,
    });
  }
  async get_search_match_index(fileId: string, rank: number) {
    return this.get('get_search_match_index', { file_id: fileId, rank });
  }
  async get_nearest_search_rank(fileId: string, currentIndex: number, direction: string) {
    return this.get('get_nearest_search_rank', {
      file_id: fileId,
      current_index: currentIndex,
      direction,
    });
  }
  async get_search_matches_range(fileId: string, start: number, count: number) {
    const res = await this.get('get_search_matches_range', {
      file_id: fileId,
      start_rank: start,
      count: count,
    });
    return JSON.stringify(res);
  }
  async get_search_results_page(fileId: string, start: number, count: number) {
    const res = await this.get('get_search_results_page', {
      file_id: fileId,
      start_rank: start,
      count: count,
    });
    return JSON.stringify(res);
  }
  async get_layer_registry() {
    return JSON.stringify(await this.get('get_layer_registry'));
  }
  async reload_plugins() {
    return this.post('reload_plugins');
  }
  async get_platform_info() {
    return this.get('platform');
  }
  async get_log_level_stats(fileId: string) {
    return this.get('log_level_stats', { file_id: fileId });
  }

  // Cache APIs
  async get_cache_config() {
    return this.get('cache_config');
  }
  async set_cache_config(cacheSizeMB: number) {
    return this.post('cache_config', { cache_size_mb: cacheSizeMB });
  }
  async clear_cache() {
    return this.post('cache/clear');
  }

  // Bookmark APIs
  async toggle_bookmark(fileId: string, lineIndex: number) {
    return this.post('toggle_bookmark', { file_id: fileId, line_index: lineIndex });
  }
  async get_bookmarks(fileId: string) {
    return this.get('get_bookmarks', { file_id: fileId });
  }
  async get_nearest_bookmark_index(fileId: string, currentIndex: number, direction: string) {
    return this.get('get_nearest_bookmark_index', {
      file_id: fileId,
      current_index: currentIndex,
      direction,
    });
  }
  async clear_bookmarks(fileId: string) {
    return this.post('clear_bookmarks', { file_id: fileId });
  }
  async get_lines_by_indices(fileId: string, indices: number[]) {
    return this.post('get_lines_by_indices', { file_id: fileId, indices });
  }
  async update_bookmark_comment(fileId: string, lineIndex: number, comment: string) {
    return this.post('update_bookmark_comment', {
      file_id: fileId,
      line_index: lineIndex,
      comment: comment,
    });
  }
  async physical_to_visual_index(fileId: string, physicalIndex: number) {
    return this.get('physical_to_visual_index', { file_id: fileId, physical_index: physicalIndex });
  }
}

/**
 * 确保桥接实例已创建。
 */
export const ensureBridge = (): Promise<FileBridgeAPI | null> => {
  if (fileBridge) return Promise.resolve(fileBridge);
  if (initPromise) return initPromise;
  initPromise = new Promise((resolve) => {
    const bridge = new WebBridge();
    fileBridge = bridge as unknown as FileBridgeAPI;
    window.fileBridge = fileBridge;
    resolve(fileBridge);
  });
  return initPromise;
};

export const initBridge = ensureBridge;

// Existing helper exports maintained for compatibility
export async function readProcessedLines(
  fileId: string,
  start: number,
  count: number,
  sessionId?: string,
  revision?: number,
): Promise<any[]> {
  if (!fileBridge) return [];
  try {
    const jsonStr = await fileBridge.read_processed_lines(
      fileId,
      start,
      count,
      sessionId,
      revision,
    );
    const data = JSON.parse(jsonStr);
    return Array.isArray(data) ? data : [];
  } catch (e) {
    logger.error('Bridge', `Failed to read processed lines:`, e);
    return [];
  }
}

function isAbortError(e: unknown): boolean {
  const err = e as { name?: unknown } | null;
  return !!err && err.name === 'AbortError';
}

/**
 * 同步图层+搜索（fire-and-forget）。
 * @param signal 可选外部 AbortSignal；缺省时内部自建 controller。
 * @returns AbortController，调用方可借此取消在途请求（取消路径静默吞掉 AbortError，不抛未捕获异常）。
 */
export function syncAll(
  fileId: string,
  layers: any[],
  search: any,
  signal?: AbortSignal,
): AbortController {
  const controller = new AbortController();
  if (!fileBridge) return controller;
  const effectiveSignal = signal ?? controller.signal;
  fileBridge
    .sync_all(fileId, JSON.stringify(layers), JSON.stringify(search), effectiveSignal)
    .catch((e) => {
      if (!isAbortError(e)) {
        logger.error('Bridge', 'syncAll error:', e);
      }
    });
  return controller;
}

/**
 * 仅同步渲染层配置 (快速响应，不重跑 Pipeline)
 */
export async function syncDecorations(fileId: string, layers: any[]): Promise<void> {
  if (!fileBridge) return;
  await fileBridge.sync_decorations(fileId, JSON.stringify(layers));
}

export async function searchRipgrep(
  fileId: string,
  query: string,
  regex: boolean = false,
  caseSensitive: boolean = false,
  wholeWord: boolean = false,
  mode: 'highlight' | 'filter' = 'highlight',
): Promise<boolean> {
  if (!fileBridge) return false;
  return fileBridge.search_ripgrep(fileId, query, regex, caseSensitive, wholeWord, mode);
}

export async function getSearchMatchIndex(fileId: string, rank: number): Promise<number> {
  if (!fileBridge) return -1;
  return await fileBridge.get_search_match_index(fileId, rank);
}

export async function getNearestSearchRank(
  fileId: string,
  currentIndex: number,
  direction: 'next' | 'prev',
): Promise<number> {
  if (!fileBridge) return -1;
  return await fileBridge.get_nearest_search_rank(fileId, currentIndex, direction);
}

export async function getLayerRegistry(): Promise<string> {
  const bridge = await ensureBridge();
  if (!bridge) return '[]';
  return await bridge.get_layer_registry();
}

export async function reloadPlugins(): Promise<boolean> {
  if (!fileBridge) return false;
  return await fileBridge.reload_plugins();
}

export async function getPlatformInfo(): Promise<string> {
  if (!fileBridge) return 'Unknown';
  return await fileBridge.get_platform_info();
}

export async function getLogLevelStats(fileId: string): Promise<Record<string, number>> {
  if (!fileBridge) return {};
  try {
    return await fileBridge.get_log_level_stats(fileId);
  } catch (e) {
    logger.error('Bridge', 'get_log_level_stats error:', e);
    return {};
  }
}

export interface CacheConfig {
  cacheSizeMB: number;
  totalBytes: number;
  fileCount: number;
}

export async function getCacheConfig(): Promise<CacheConfig | null> {
  if (!fileBridge) return null;
  try {
    return await fileBridge.get_cache_config();
  } catch (e) {
    logger.error('Bridge', 'get_cache_config error:', e);
    return null;
  }
}

export async function setCacheConfig(cacheSizeMB: number): Promise<boolean> {
  if (!fileBridge) return false;
  try {
    return await fileBridge.set_cache_config(cacheSizeMB);
  } catch (e) {
    logger.error('Bridge', 'set_cache_config error:', e);
    return false;
  }
}

export async function clearCache(): Promise<boolean> {
  if (!fileBridge) return false;
  try {
    return await fileBridge.clear_cache();
  } catch (e) {
    logger.error('Bridge', 'clear_cache error:', e);
    return false;
  }
}

export function signalReady(): void {
  if (fileBridge) fileBridge.ready();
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
    const response = await apiFetch(`${BACKEND_URL}/api/search_workspace`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        root,
        query,
        regex: options.regex ?? false,
        case_sensitive: options.caseSensitive ?? false,
        whole_word: options.wholeWord ?? false,
        max_results: options.maxResults ?? 1000,
      }),
      signal: options.signal,
    });
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    return (await response.json()) as WorkspaceSearchResult;
  } catch (e) {
    if (e instanceof DOMException && e.name === 'AbortError') {
      return { files: [], total: 0, truncated: false, error: '' };
    }
    return { files: [], total: 0, truncated: false, error: `工作区搜索失败: ${e}` };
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
    const response = await apiFetch(`${BACKEND_URL}/api/export_visible_content`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        file_id: fileId,
        format,
        include_line_numbers: includeLineNumbers,
      }),
    });
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    return (await response.json()) as ExportVisibleContentResult;
  } catch (e) {
    return { error: `导出失败: ${e}` };
  }
}

export async function getSearchMatchesRange(
  fileId: string,
  startRank: number,
  count: number,
): Promise<number[]> {
  if (!fileBridge) return [];
  try {
    const json = await fileBridge.get_search_matches_range(fileId, startRank, count);
    return JSON.parse(json);
  } catch (e) {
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
  if (!fileBridge) return [];
  try {
    const json = await fileBridge.get_search_results_page(fileId, startRank, count);
    return JSON.parse(json);
  } catch (e) {
    logger.error('Bridge', 'getSearchResultsPage error:', e);
    return [];
  }
}

export async function openFile(fileId: string, path: string): Promise<boolean> {
  if (!fileBridge) return false;
  timingLog('open_file.request', fileId);
  return fileBridge.open_file(fileId, path);
}

async function readJsonBody(response: Response, endpoint: string): Promise<unknown> {
  try {
    return await response.json();
  } catch {
    throw new BridgeHttpError(
      response.status,
      endpoint,
      `Bridge response is not JSON: ${endpoint}`,
    );
  }
}

/** 打开文件并保留非法文本的结构化检查结果；旧调用方继续使用 openFile。 */
export async function openFileDetailed(
  fileId: string,
  path: string,
  encoding?: string,
): Promise<OpenFileDetailedResult> {
  timingLog('open_file.request', fileId);
  const endpoint = 'open_file';
  const response = await apiFetch(`${BACKEND_URL}/api/${endpoint}`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      file_id: fileId,
      file_path: path,
      ...(encoding ? { encoding } : {}),
    }),
  });
  if (response.status === 422) {
    return normalizeOpenFileResult(await readJsonBody(response, endpoint));
  }
  if (!response.ok) {
    throw new BridgeHttpError(
      response.status,
      endpoint,
      `Bridge request failed: ${endpoint} (HTTP ${response.status})`,
    );
  }
  return normalizeOpenFileResult(await readJsonBody(response, endpoint));
}

/** 只读复查文件文本合法性，不修改后端会话或工作区。 */
export async function inspectTextFile(path: string, encoding?: string): Promise<TextInspection> {
  const endpoint = 'inspect_text_file';
  const response = await apiFetch(`${BACKEND_URL}/api/${endpoint}`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ file_path: path, ...(encoding ? { encoding } : {}) }),
  });
  if (!response.ok) {
    const body = await readJsonBody(response, endpoint).catch(() => null);
    const error = asErrorText(body);
    throw new BridgeHttpError(
      response.status,
      endpoint,
      error || `Bridge request failed: ${endpoint} (HTTP ${response.status})`,
    );
  }
  const inspection = normalizeTextInspection(await readJsonBody(response, endpoint));
  if (!inspection) {
    throw new BridgeHttpError(
      response.status,
      endpoint,
      `Invalid inspection response: ${endpoint}`,
    );
  }
  return inspection;
}

function asErrorText(value: unknown): string | undefined {
  if (value && typeof value === 'object' && 'error' in value) {
    const error = (value as { error?: unknown }).error;
    return typeof error === 'string' ? error : undefined;
  }
  return undefined;
}

export async function fetchEncodings(): Promise<EncodingOption[]> {
  const response = await apiFetch(`${BACKEND_URL}/api/encodings`);
  if (!response.ok) {
    throw new BridgeHttpError(response.status, 'encodings', 'Failed to load encodings');
  }
  return normalizeEncodingOptions(await readJsonBody(response, 'encodings'));
}

export async function startInvalidLogConversion(
  path: string,
  inspection: TextInspection,
  policyId: string,
): Promise<StartConversionResult> {
  if (!inspection.snapshot) {
    return { ok: false, code: 'invalid_snapshot' };
  }
  const endpoint = 'convert_invalid_log';
  const response = await apiFetch(`${BACKEND_URL}/api/${endpoint}`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      file_path: path,
      encoding: inspection.encoding,
      policy_id: policyId,
      snapshot: inspection.snapshot,
    }),
  });
  if (!response.ok) {
    throw new BridgeHttpError(
      response.status,
      endpoint,
      `Bridge request failed: ${endpoint} (HTTP ${response.status})`,
    );
  }
  return normalizeStartConversionResult(await readJsonBody(response, endpoint));
}

export async function getInvalidLogConversion(operationId: string): Promise<ConversionOperation> {
  const endpoint = `convert_log_file/${encodeURIComponent(operationId)}`;
  const response = await apiFetch(`${BACKEND_URL}/api/${endpoint}`);
  if (!response.ok) {
    throw new BridgeHttpError(response.status, endpoint, 'Conversion status request failed');
  }
  const operation = normalizeConversionOperation(await readJsonBody(response, endpoint));
  if (!operation) {
    throw new BridgeHttpError(response.status, endpoint, 'Invalid conversion response');
  }
  return operation;
}

export async function cancelInvalidLogConversion(
  operationId: string,
): Promise<ConversionOperation | null> {
  const endpoint = 'convert_invalid_log/cancel';
  const response = await apiFetch(`${BACKEND_URL}/api/${endpoint}`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ operation_id: operationId }),
  });
  if (!response.ok) {
    throw new BridgeHttpError(response.status, endpoint, 'Conversion cancel request failed');
  }
  return normalizeConversionOperation(await readJsonBody(response, endpoint));
}

/** 查询后端当前会话 file_id 列表；失败返回 null（调用方跳过恢复，不抛错）。 */
export async function getOpenFileIds(): Promise<string[] | null> {
  if (!fileBridge) return null;
  try {
    return await fileBridge.get_open_file_ids();
  } catch (e) {
    logger.error('Bridge', 'get_open_file_ids error:', e);
    return null;
  }
}

export async function setFileEncoding(fileId: string, encoding: string): Promise<boolean> {
  if (!fileBridge) return false;
  try {
    return Boolean(await fileBridge.set_file_encoding(fileId, encoding));
  } catch (e) {
    logger.error('Bridge', 'setFileEncoding error:', e);
    return false;
  }
}

/** 切换编码并保留结构化失败检查（422），用于提示候选编码而不仅返回布尔值。 */
export async function setFileEncodingDetailed(
  fileId: string,
  encoding: string,
): Promise<OpenFileDetailedResult> {
  const endpoint = 'set_file_encoding';
  const response = await apiFetch(`${BACKEND_URL}/api/${endpoint}`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ file_id: fileId, encoding }),
  });
  if (response.status === 422) {
    return normalizeOpenFileResult(await readJsonBody(response, endpoint));
  }
  if (!response.ok) {
    throw new BridgeHttpError(
      response.status,
      endpoint,
      `Bridge request failed: ${endpoint} (HTTP ${response.status})`,
    );
  }
  return normalizeOpenFileResult(await readJsonBody(response, endpoint));
}

export async function closeFile(fileId: string): Promise<void> {
  if (!fileBridge) return;
  return fileBridge.close_file(fileId);
}

export async function selectFiles(): Promise<string[]> {
  if (!fileBridge) return [];
  try {
    const jsonStr = await fileBridge.select_files();
    return JSON.parse(jsonStr);
  } catch (e) {
    return [];
  }
}

export async function selectFolder(): Promise<string> {
  if (!fileBridge) return '';
  return fileBridge.select_folder();
}

export async function hasNativeDialogs(): Promise<boolean> {
  if (!fileBridge) return false;
  try {
    return await fileBridge.has_native_dialogs();
  } catch {
    return false;
  }
}

export async function listLogsInFolder(folderPath: string): Promise<any[]> {
  if (!fileBridge) return [];
  try {
    const jsonStr = await fileBridge.list_logs_in_folder(folderPath);
    return JSON.parse(jsonStr);
  } catch (e) {
    return [];
  }
}

export async function listDirectory(folderPath: string): Promise<any[]> {
  if (!fileBridge) return [];
  try {
    const jsonStr = await fileBridge.list_directory(folderPath);
    return JSON.parse(jsonStr);
  } catch (e) {
    return [];
  }
}

export interface WorkspaceConfigFile {
  path: string;
  name: string;
  size: number;
  layers: any[];
  wasOpen?: boolean; // 文件当前是否在编辑区（默认 true）
}

export interface WorkspaceConfig {
  version: number;
  lastModified: string;
  files?: WorkspaceConfigFile[];
  activeFilePath?: string | null;
  layers?: any[];
  /** dockview 布局 JSON（toJSON 结果），随工作区持久化，刷新后恢复一致的布局 */
  layout?: string;
}

export async function saveWorkspaceConfig(
  folderPath: string,
  config: WorkspaceConfig,
): Promise<boolean> {
  if (!fileBridge) return false;
  return await fileBridge.save_workspace_config(folderPath, JSON.stringify(config));
}

export async function loadWorkspaceConfig(folderPath: string): Promise<WorkspaceConfig | null> {
  if (!fileBridge) return null;
  try {
    const jsonStr = await fileBridge.load_workspace_config(folderPath);
    if (!jsonStr) return null;
    return JSON.parse(jsonStr) as WorkspaceConfig;
  } catch (e) {
    return null;
  }
}

// ============================================================
// 工作区统一存储 API（布局/书签/设置经 KV，文件历史经 files 表）
// ============================================================

/**
 * 读取工作区 KV 状态（如 layout / bookmarks.<path>）。
 * @returns 状态值字符串；不存在返回 null
 */
export async function getWorkspaceState(key: string, folderPath?: string): Promise<string | null> {
  if (!fileBridge) return null;
  try {
    const value = await fileBridge.get_workspace_state(key, folderPath);
    return typeof value === 'string' && value.length > 0 ? value : null;
  } catch (e) {
    logger.error('Bridge', `getWorkspaceState(${key}) error:`, e);
    return null;
  }
}

/**
 * 原子写工作区 KV 状态。
 */
export async function putWorkspaceState(
  folderPath: string,
  key: string,
  value: string,
): Promise<boolean> {
  if (!fileBridge) return false;
  try {
    return !!(await fileBridge.put_workspace_state(folderPath, key, value));
  } catch (e) {
    logger.error('Bridge', `putWorkspaceState(${key}) error:`, e);
    return false;
  }
}

/**
 * 从工作区文件历史中删除单条记录（幂等）。
 */
export async function removeWorkspaceFile(folderPath: string, path: string): Promise<boolean> {
  if (!fileBridge) return false;
  try {
    return !!(await fileBridge.remove_workspace_file(folderPath, path));
  } catch (e) {
    logger.error('Bridge', `removeWorkspaceFile(${path}) error:`, e);
    return false;
  }
}

// ============================================================
// 书签 API (Bookmark APIs)
// ============================================================

/**
 * 切换指定行的书签状态
 * @returns 更新后的书签对象 {lineIndex: comment}
 */
export async function toggleBookmark(
  fileId: string,
  lineIndex: number,
): Promise<Record<number, string>> {
  if (!fileBridge) return {};
  try {
    const res = await fileBridge.toggle_bookmark(fileId, lineIndex);
    return typeof res === 'string' ? JSON.parse(res) : res;
  } catch (e) {
    logger.error('Bridge', 'toggleBookmark error:', e);
    return {};
  }
}

/**
 * 获取当前文件的书签列表
 */
export async function getBookmarks(fileId: string): Promise<Record<number, string>> {
  if (!fileBridge) return {};
  try {
    const res = await fileBridge.get_bookmarks(fileId);
    return typeof res === 'string' ? JSON.parse(res) : res;
  } catch (e) {
    logger.error('Bridge', 'getBookmarks error:', e);
    return {};
  }
}

/**
 * 获取最近的书签索引
 */
export async function getNearestBookmarkIndex(
  fileId: string,
  currentIndex: number,
  direction: 'next' | 'prev',
): Promise<number> {
  if (!fileBridge) return -1;
  try {
    return await fileBridge.get_nearest_bookmark_index(fileId, currentIndex, direction);
  } catch (e) {
    logger.error('Bridge', 'getNearestBookmarkIndex error:', e);
    return -1;
  }
}

/**
 * 清除指定文件的所有书签
 */
export async function clearBookmarks(fileId: string): Promise<Record<number, string>> {
  if (!fileBridge) return {};
  try {
    const res = await fileBridge.clear_bookmarks(fileId);
    return typeof res === 'string' ? JSON.parse(res) : res;
  } catch (e) {
    logger.error('Bridge', 'clearBookmarks error:', e);
    return {};
  }
}

/**
 * 更新书签注释
 */
export async function updateBookmarkComment(
  fileId: string,
  lineIndex: number,
  comment: string,
): Promise<Record<number, string>> {
  const bridge = await ensureBridge();
  if (!bridge) return {};
  try {
    const res = await bridge.update_bookmark_comment(fileId, lineIndex, comment);
    return typeof res === 'string' ? JSON.parse(res) : res;
  } catch (e) {
    logger.error('Bridge', 'updateBookmarkComment error:', e);
    return {};
  }
}

/**
 * 获取指定索引的行内容（纯文本）
 */
export async function getLinesByIndices(
  fileId: string,
  indices: number[],
): Promise<{ index: number; text: string }[]> {
  if (!fileBridge) return [];
  try {
    const res = await fileBridge.get_lines_by_indices(fileId, indices);
    return typeof res === 'string' ? JSON.parse(res) : res;
  } catch (e) {
    logger.error('Bridge', 'getLinesByIndices error:', e);
    return [];
  }
}

/**
 * 将物理行索引转换为虚拟行索引
 */
export async function physicalToVisualIndex(
  fileId: string,
  physicalIndex: number,
): Promise<number> {
  if (!fileBridge) return physicalIndex;
  try {
    const res = await fileBridge.physical_to_visual_index(fileId, physicalIndex);
    return typeof res === 'number' ? res : physicalIndex;
  } catch (e) {
    logger.error('Bridge', 'physicalToVisualIndex error:', e);
    return physicalIndex;
  }
}
