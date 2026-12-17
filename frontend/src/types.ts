export enum LayerType {
  FILTER = 'FILTER',
  JSON_FIELD = 'JSON_FIELD',
  JSON_FIELD_HIGHLIGHT = 'JSON_FIELD_HIGHLIGHT',
  HIGHLIGHT = 'HIGHLIGHT',
  ROWTINT = 'ROWTINT',
  RANGE = 'RANGE',
  MARK = 'MARK',
  TIME_RANGE = 'TIME_RANGE',
  TIME_RANGE_FILTER = 'TIME_RANGE_FILTER',
  RELATIVE_TIME_FILTER = 'RELATIVE_TIME_FILTER',
  LEVEL = 'LEVEL',
  TRANSFORM = 'TRANSFORM',
  EXTRACT = 'EXTRACT',
  FOLDER = 'FOLDER',
  PYTHON = 'PYTHON',
  BOOKMARK = 'BOOKMARK',
}

export interface LayerUIField {
  name: string;
  type: 'str' | 'int' | 'bool' | 'dropdown' | 'color' | 'multiselect' | 'search' | 'range';
  display_name: string;
  value?: any;
  info?: string;
  options?: Array<string | { label: string; value: string }>;
  min?: number;
  max?: number;
}

export interface LayerRegistryEntry {
  type: string;
  display_name: string;
  description: string;
  icon: string;
  ui_schema: LayerUIField[];
  /** 后端注册表分类：filtering / transform / rendering */
  category?: string;
  is_builtin: boolean;
  /** 系统托管图层（如 BOOKMARK）不在添加菜单展示，也不能手动添加 */
  is_system_managed?: boolean;
}

export interface LayerConfig {
  query?: string;
  regex?: boolean;
  caseSensitive?: boolean;
  wholeWord?: boolean;
  invert?: boolean;
  levels?: string[];
  color?: string;
  opacity?: number;
  [key: string]: any; // Allow custom fields for Python layers
}

export interface LogLayer {
  id: string;
  name: string;
  type: LayerType;
  enabled: boolean;
  isLocked?: boolean;
  isCollapsed?: boolean;
  isSystemManaged?: boolean; // 系统托管图层，默认隐藏
  groupId?: string;
  config: LayerConfig;
}

export interface LayerPreset {
  id: string;
  name: string;
  layers: LogLayer[];
}

export interface LayerStats {
  count: number;
  distribution: number[];
}

// 日志级别统计（后端 /api/log_level_stats 响应类型，前端暂未展示）
export interface LogLevelStats {
  FATAL: number;
  ERROR: number;
  WARN: number;
  INFO: number;
  DEBUG: number;
  TRACE: number;
  [key: string]: number;
}

// 搜索配置与模式（自 useSearch 提升，供 zustand store 与渲染层共用）
export type SearchMode = 'highlight' | 'filter';

export interface SearchConfig {
  regex: boolean;
  caseSensitive: boolean;
  wholeWord?: boolean;
  mode?: SearchMode;
}

export interface LogLine {
  index: number;
  content: string;
  displayContent?: string;
}

export interface ProcessedCache {
  searchMatchCount?: number;
  layerStats?: Record<string, { count: number; distribution: number[] }>;
  [key: string]: any;
}

// --- Bridge Interface ---

export interface FileBridgeAPI {
  // File operations
  open_file(fileId: string, path: string): Promise<boolean>;
  get_open_file_ids(): Promise<string[]>;
  set_file_encoding(fileId: string, encoding: string): Promise<boolean>;
  close_file(fileId: string): Promise<void>;
  select_files(): Promise<string>;
  select_folder(): Promise<string>;
  list_logs_in_folder(folderPath: string): Promise<string>;
  list_directory(folderPath: string): Promise<string>;
  save_workspace_config(folderPath: string, configJson: string): Promise<boolean>;
  load_workspace_config(folderPath: string): Promise<string>;
  get_workspace_state(key: string, folderPath?: string): Promise<string>;
  put_workspace_state(folderPath: string, key: string, value: string): Promise<boolean>;
  get_workspace_files(folderPath?: string): Promise<unknown[]>;
  put_workspace_files(folderPath: string, files: unknown[]): Promise<boolean>;
  remove_workspace_file(folderPath: string, path: string): Promise<boolean>;
  ready(): Promise<void>;

  // Bookmark operations
  toggle_bookmark(fileId: string, lineIndex: number): Promise<Record<number, string>>;
  get_bookmarks(fileId: string): Promise<Record<number, string>>;
  clear_bookmarks(fileId: string): Promise<Record<number, string>>;
  update_bookmark_comment(
    fileId: string,
    lineIndex: number,
    comment: string,
  ): Promise<Record<number, string>>;
  get_nearest_bookmark_index(
    fileId: string,
    currentIndex: number,
    direction: string,
  ): Promise<number>;
  get_lines_by_indices(fileId: string, indices: number[]): Promise<string>;
  physical_to_visual_index(fileId: string, physicalIndex: number): Promise<number>;

  // Pipeline operations
  sync_layers(fileId: string, layersJson: string): Promise<boolean>;
  sync_all(
    fileId: string,
    layersJson: string,
    searchJson: string,
    signal?: AbortSignal,
  ): Promise<boolean>;
  sync_decorations(fileId: string, layersJson: string): Promise<boolean>;
  read_processed_lines(
    fileId: string,
    start: number,
    count: number,
    sessionId?: string,
    revision?: number,
  ): Promise<string>;

  // Platform operations
  has_native_dialogs(): Promise<boolean>;

  // Search operations
  search_ripgrep(
    fileId: string,
    query: string,
    regex: boolean,
    caseSensitive: boolean,
    wholeWord?: boolean,
    mode?: 'highlight' | 'filter',
  ): Promise<boolean>;
  get_search_match_index(fileId: string, rank: number): Promise<number>;
  get_nearest_search_rank(fileId: string, currentIndex: number, direction: string): Promise<number>;
  get_search_matches_range(fileId: string, startRank: number, count: number): Promise<string>;
  get_search_results_page(fileId: string, startRank: number, count: number): Promise<string>;

  // Registry operations
  get_layer_registry(): Promise<string>;
  reload_plugins(): Promise<boolean>;
  get_platform_info(): Promise<string>;
  get_log_level_stats(fileId: string): Promise<Record<string, number>>;

  // Cache operations
  get_cache_config(): Promise<{ cacheSizeMB: number; totalBytes: number; fileCount: number }>;
  set_cache_config(cacheSizeMB: number): Promise<boolean>;
  clear_cache(): Promise<boolean>;

  // Signals
  reconnected: {
    connect: (cb: () => void) => void;
    disconnect: (cb: () => void) => void;
  };
  fileLoaded: {
    connect: (cb: (fileId: string, payloadJson: string) => void) => void;
    disconnect: (cb: (fileId: string, payloadJson: string) => void) => void;
  };
  fileWatchUpdated?: {
    connect: (cb: (status: import('./hooks/useFileWatch').FileWatchStatus) => void) => void;
    disconnect: (cb: (status: import('./hooks/useFileWatch').FileWatchStatus) => void) => void;
  };
  pipelineFinished: {
    connect: (cb: (fileId: string, newTotal: number, matchCount: number) => void) => void;
  };
  statsFinished: { connect: (cb: (fileId: string, statsJson: string) => void) => void };
  operationStarted: { connect: (cb: (fileId: string, opName: string) => void) => void };
  operationProgress: { connect: (cb: (fileId: string, opName: string, p: number) => void) => void };
  operationError: { connect: (cb: (fileId: string, opName: string, msg: string) => void) => void };
  operationStatusChanged: {
    connect: (cb: (fileId: string, status: string, p: number) => void) => void;
  };
  pendingFilesCount: { connect: (cb: (count: number) => void) => void };
  workspaceOpened: { connect: (cb: (path: string) => void) => void };
  frontendReady: { connect: (cb: () => void) => void };
}

declare global {
  interface Window {
    qt?: { webChannelTransport: any };
    fileBridge?: FileBridgeAPI;
  }
}
