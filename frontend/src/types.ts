import type { DisplayLayout } from './generated/rpc';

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

// 日志级别统计（get_log_level_stats RPC 响应类型，前端暂未展示）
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
  /** 是否搜索处于折叠状态的隐藏段（默认关闭） */
  includeHidden?: boolean;
}

export interface LogLine {
  index: number;
  content: string;
  displayContent?: string;
  /** 引擎计算的可见行渲染段（主题无关 style_token，字节范围） */
  segments?: Array<{ start: number; end: number; styleToken: string }>;
  rowStyle?: { backgroundToken?: string | null; colorToken?: string | null } | null;
}

export interface ProcessedCache {
  searchMatchCount?: number;
  layerStats?: Record<string, { count: number; distribution: number[] }>;
  [key: string]: any;
}

// --- Bridge Interface ---

export interface FileBridgeAPI {
  // 握手：等待连接与订阅快照后通知宿主就绪
  ready(): Promise<void>;

  // Signals
  reconnected: {
    connect: (cb: () => void) => void;
    disconnect: (cb: () => void) => void;
  };
  fileLoaded: {
    connect: (cb: (fileId: string, payloadJson: string | Record<string, unknown>) => void) => void;
    disconnect: (
      cb: (fileId: string, payloadJson: string | Record<string, unknown>) => void,
    ) => void;
  };
  fileWatchUpdated?: {
    connect: (cb: (status: import('./hooks/useFileWatch').FileWatchStatus) => void) => void;
    disconnect: (cb: (status: import('./hooks/useFileWatch').FileWatchStatus) => void) => void;
  };
  pipelineFinished: {
    connect: (
      cb: (
        fileId: string,
        newTotal: number,
        matchCount: number,
        displayLayout?: DisplayLayout,
      ) => void,
    ) => void;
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
