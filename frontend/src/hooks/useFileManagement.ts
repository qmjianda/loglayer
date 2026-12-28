/**
 * useFileManagement - File state management hook
 *
 * Manages file list, active file, loading states, and file operations.
 * Works with useBridge callbacks for backend integration.
 */

import { logger } from '../utils/logger';
import React, { useState, useCallback, useMemo, useRef } from 'react';
import { LogLayer, LayerType } from '../types';
import {
  openFile,
  openFileDetailed,
  closeFile,
  selectFiles,
  selectFolder,
  listLogsInFolder,
} from '../bridge_client';
import type { OpenFileDetailedResult, TextInspection } from '../utils/invalidLogFile';
import { basename, removeFromSet, addToSet } from '../utils';
import { baseNameForPath, isAbsoluteFsPath, pathKey } from '../utils/pathIdentity';
import { invalidateBookmarkCache } from './useBookmarks';
import { timingLog } from '../utils/timing';
import type { ConvertedFromMetadata, FileLoadedInfo } from './useBridge';

// File data interface - exported for use in other modules
export interface FileData {
  id: string;
  name: string;
  size: number;
  /** 当前可见命中行数（过滤/搜索过滤后；状态栏主计数） */
  lineCount: number;
  /** 原始物理总行数（物理行号/Ctrl+G 范围） */
  rawCount: number;
  /** 当前显示行总数（可见行 + 展开上下文 + 前导占位；虚拟滚动几何用） */
  displayCount?: number;
  /** 隐藏段数量（状态栏「隐藏 N 段」） */
  hiddenRunCount?: number;
  /** 已展开隐藏段数量（调试/展示用，不纳入状态栏主计数） */
  expandedRunCount?: number;
  /** 宿主显示布局修订号（展示行缓存失效与过期请求校验） */
  layoutRevision?: number;
  layers: LogLayer[];
  isBridged: true;
  path?: string;
  encoding?: string;
  encodingLabel?: string;
  encodingSource?: string;
  jsonLines?: boolean;
  jsonFieldPaths?: string[];
  jsonFieldValues?: Record<string, string[]>;
  isConverted?: boolean;
  convertedFrom?: ConvertedFromMetadata;
  wasOpen?: boolean; // 文件当前是否在编辑区（用于工作区恢复）
  history?: {
    past: LogLayer[][];
    future: LogLayer[][];
  };
}

// Processed cache per file
export interface ProcessedCache {
  layerStats: Record<string, { count: number; distribution: number[] }>;
  searchMatchCount: number;
  /** 有效匹配数对应的显示布局修订号（防止迟到事件回退计数） */
  searchLayoutRevision?: number;
}

// Global counts cache (replacing window._BRIDGED_COUNTS)
const bridgedCounts: Record<string, number> = {};
export function getBridgedCount(fileId: string): number | undefined {
  return bridgedCounts[fileId];
}
export function setBridgedCount(fileId: string, count: number): void {
  bridgedCounts[fileId] = count;
}
export function clearBridgedCount(fileId: string): void {
  delete bridgedCounts[fileId];
}

export interface InvalidLogFileState {
  fileId: string;
  path: string;
  name: string;
  inspection: TextInspection;
}

export interface UseFileManagementReturn {
  // 非法文本日志打开被阻断时的提示状态
  invalidLogFile: InvalidLogFileState | null;
  clearInvalidLogFile: () => void; // File state
  files: FileData[];
  setFiles: React.Dispatch<React.SetStateAction<FileData[]>>;
  activeFileId: string | null;
  activeFile: FileData | undefined;

  // Loading state
  loadingFileIds: Set<string>;
  indexingFileIds: Set<string>;
  setIndexingFileIds: React.Dispatch<React.SetStateAction<Set<string>>>;
  pendingCliFiles: number;
  setPendingCliFiles: React.Dispatch<React.SetStateAction<number>>;

  // Processed cache
  processedCache: Record<string, ProcessedCache>;
  setProcessedCache: React.Dispatch<React.SetStateAction<Record<string, ProcessedCache>>>;

  // Update trigger for LogViewer
  bridgedUpdateTrigger: number;
  triggerUpdate: () => void;

  // File operations
  setActiveFileId: (fileId: string | null) => void;
  handleFileActivate: (fileId: string) => void;
  handleFileRemove: (fileId: string) => void;
  handleFileClosed: (fileId: string) => void;
  addNewFiles: (
    files: { name: string; size?: number; path: string; encoding?: string }[],
    autoActivateFirst?: boolean,
  ) => void;
  handleNativeFileSelect: () => Promise<void>;
  handleNativeFolderSelect: () => Promise<{ path: string; name: string } | null>;
  handleOpenFileByPath: (path: string, name: string) => void;
  reopenFileForRecovery: (fileId: string, path: string) => Promise<boolean>;

  // Refs for file inputs
  fileInputRef: React.RefObject<HTMLInputElement | null>;
  folderInputRef: React.RefObject<HTMLInputElement | null>;

  // File upload handlers
  handleFileUpload: (event: React.ChangeEvent<HTMLInputElement>) => void;
  handleFolderUpload: (event: React.ChangeEvent<HTMLInputElement>) => void;

  // Mark file as loading finished
  markFileLoaded: (fileId: string) => void;

  // Apply backend fileLoaded signal (pure list update + side effects outside updater)
  applyFileLoaded: (fileId: string, info: FileLoadedInfo) => boolean;
}

/**
 * 计算 fileLoaded 信号对文件列表的纯状态变更。
 *
 * - 未知的非 CLI 文件、已关闭的非 CLI 文件：返回原数组；
 * - CLI 文件可加入列表，或在关闭后重新激活；
 * - 已有打开文件只更新元数据，保持列表顺序。
 */
export function mergeFileLoaded(
  prev: FileData[],
  fileId: string,
  info: FileLoadedInfo,
  allowAppend = false,
): FileData[] {
  const index = prev.findIndex((file) => file.id === fileId);
  const isCli = fileId.startsWith('cli-');

  if (index === -1) {
    if (!isCli && !allowAppend) return prev;
    return [
      ...prev,
      {
        id: fileId,
        name: info.name,
        size: info.size,
        lineCount: info.lineCount,
        rawCount: info.lineCount,
        displayCount: info.displayLayout?.displayLen ?? info.lineCount,
        hiddenRunCount: info.displayLayout?.hiddenRunCount ?? 0,
        expandedRunCount: info.displayLayout?.expandedRunCount ?? 0,
        layoutRevision: info.displayLayout?.layoutRevision ?? 0,
        layers: [],
        isBridged: true,
        path: info.path || info.name,
        encoding: info.encoding,
        encodingLabel: info.encodingLabel,
        encodingSource: info.encodingSource,
        jsonLines: info.jsonLines ?? false,
        jsonFieldPaths: info.jsonFieldPaths ?? [],
        jsonFieldValues: info.jsonFieldValues ?? {},
        isConverted: info.isConverted === true && !!info.convertedFrom,
        convertedFrom: info.isConverted === true ? info.convertedFrom : undefined,
        wasOpen: true,
        history: { past: [], future: [] },
      },
    ];
  }

  const oldFile = prev[index];
  if (oldFile.wasOpen === false && !isCli && !allowAppend) return prev;

  // FileLoaded 是打开/恢复后的权威快照：即使重新打开的新会话修订号从 0 重新开始，
  // 也必须以快照布局为准，避免保留旧会话的布局修订号导致新会话读取全部被判过期。
  const next = [...prev];
  next[index] = {
    ...oldFile,
    lineCount: info.lineCount,
    rawCount: info.lineCount,
    displayCount: info.displayLayout?.displayLen ?? info.lineCount,
    hiddenRunCount: info.displayLayout?.hiddenRunCount ?? oldFile.hiddenRunCount ?? 0,
    expandedRunCount: info.displayLayout?.expandedRunCount ?? 0,
    layoutRevision: info.displayLayout?.layoutRevision ?? oldFile.layoutRevision ?? 0,
    size: info.size,
    path: info.path || oldFile.path,
    encoding: info.encoding ?? oldFile.encoding,
    encodingLabel: info.encodingLabel ?? oldFile.encodingLabel,
    encodingSource: info.encodingSource ?? oldFile.encodingSource,
    jsonLines: info.jsonLines ?? oldFile.jsonLines ?? false,
    jsonFieldPaths: info.jsonFieldPaths ?? oldFile.jsonFieldPaths ?? [],
    jsonFieldValues: info.jsonFieldValues ?? oldFile.jsonFieldValues ?? {},
    isConverted: info.isConverted ?? oldFile.isConverted ?? false,
    convertedFrom: info.convertedFrom ?? oldFile.convertedFrom,
    wasOpen: true,
  };
  return next;
}

/**
 * 按路径查找已打开的同一文件：
 * - 绝对路径只做平台感知规范化后的精确匹配，避免同名不同目录/后缀重叠误激活旧文件；
 * - Unix 大小写敏感且反斜杠是合法文件名字符，不得套用 Windows 归一；
 * - 仅对历史遗留的非绝对路径条目（如 CLI 裸文件名）保留 basename 兼容回退；
 * - 传入裸文件名/相对路径时保留相对匹配语义。
 */
export function findExistingFileByPath(
  files: FileData[],
  path: string,
  name?: string,
): FileData | undefined {
  const target = pathKey(path);
  if (!target) return undefined;
  const targetBase = pathKey(baseNameForPath(path || name || ''));
  const targetIsAbsolute = isAbsoluteFsPath(path);

  return files.find((file) => {
    const fp = pathKey(file.path);
    const fn = pathKey(file.name);

    if (targetIsAbsolute) {
      if (fp && fp === target) return true;
      // 遗留 CLI 条目 path 可能只是裸文件名（非绝对路径）
      if (fp && !isAbsoluteFsPath(file.path) && fp === targetBase) return true;
      if (!fp && fn && fn === targetBase) return true;
      return false;
    }

    if (fp === target || fn === target) return true;
    if (fp.endsWith('/' + target)) return true;
    if (fn === targetBase) return true;
    return false;
  });
}

export function useFileManagement(): UseFileManagementReturn {
  // File state
  const [files, setFiles] = useState<FileData[]>([]);
  const [activeFileId, setActiveFileIdState] = useState<string | null>(null);

  // Loading state
  const [loadingFileIds, setLoadingFileIds] = useState<Set<string>>(new Set());
  const [indexingFileIds, setIndexingFileIds] = useState<Set<string>>(new Set());
  const [pendingCliFiles, setPendingCliFiles] = useState<number>(0);

  // Processed cache per file
  const [processedCache, setProcessedCache] = useState<Record<string, ProcessedCache>>({});
  const [invalidLogFile, setInvalidLogFile] = useState<InvalidLogFileState | null>(null);
  const clearInvalidLogFile = useCallback(() => setInvalidLogFile(null), []);

  // Update trigger for LogViewer
  const [bridgedUpdateTrigger, setBridgedUpdateTrigger] = useState(0);

  // File input refs
  const fileInputRef = useRef<HTMLInputElement>(null);
  const folderInputRef = useRef<HTMLInputElement>(null);

  // Latest files ref for idempotent external callbacks
  const filesRef = useRef(files);
  filesRef.current = files;

  // 已调用 openFile、等待 fileLoaded 的文件。用于跨过 wasOpen=true 尚未提交的窗口。
  const openingFileIdsRef = useRef<Set<string>>(new Set());

  // Derive active file
  const activeFile = useMemo(() => files.find((f) => f.id === activeFileId), [files, activeFileId]);

  // Trigger update for LogViewer
  const triggerUpdate = useCallback(() => {
    setBridgedUpdateTrigger((v) => v + 1);
  }, []);

  // Set active file (driven externally by dockview onDidActiveChange)
  const setActiveFileId = useCallback((fileId: string | null) => {
    setActiveFileIdState(fileId);
  }, []);

  // 打开请求失败/异常的统一清理，避免 loading 骨架永久停留
  const clearFileLoading = useCallback((fileId: string) => {
    openingFileIdsRef.current.delete(fileId);
    setLoadingFileIds((prev) => removeFromSet(prev, fileId));
  }, []);

  const requestBackendOpen = useCallback(
    async (fileId: string, path: string, encoding?: string): Promise<OpenFileDetailedResult> => {
      // 旧单测只 mock openFile；新流程通过详细接口取得非法文本检查结果。
      if (typeof openFileDetailed === 'function') {
        return openFileDetailed(fileId, path, encoding);
      }
      return { ok: Boolean(await openFile(fileId, path)) };
    },
    [],
  );

  // Activate file
  const handleFileActivate = useCallback(
    (fileId: string) => {
      const previousActiveId = activeFileId;
      const file = files.find((f) => f.id === fileId);
      // Change UI state if needed
      if (activeFileId !== fileId) {
        setActiveFileId(fileId);
      }

      if (!file?.path) return;

      // 激活的文件视为在编辑区打开
      setFiles((prev) => prev.map((f) => (f.id === fileId ? { ...f, wasOpen: true } : f)));

      // Check if backend has this file open
      const isLoaded = getBridgedCount(fileId) !== undefined;

      // Still trigger openFile if backend is not synchronized
      if (!isLoaded && !loadingFileIds.has(fileId)) {
        openingFileIdsRef.current.add(fileId);
        setLoadingFileIds((prev) => new Set(prev).add(fileId));
        timingLog('loading.start', fileId, 'activate');
        requestBackendOpen(fileId, file.path)
          .then((result) => {
            if (result.ok) return;
            clearFileLoading(fileId);
            if (result.inspection) {
              // 非法日志不成为活动文件，恢复之前的打开状态
              setActiveFileId(previousActiveId);
              setFiles((prev) =>
                prev.map((f) => (f.id === fileId ? { ...f, wasOpen: file.wasOpen ?? false } : f)),
              );
              setInvalidLogFile({
                fileId,
                path: file.path || '',
                name: file.name,
                inspection: result.inspection,
              });
              return;
            }
            logger.error(
              'useFileManagement',
              `Failed to open file: ${file.path} (可能路径已变更，请重新选择文件)`,
            );
          })
          .catch((error) => {
            logger.error('useFileManagement', `Error opening file: ${file.path}`, error);
            clearFileLoading(fileId);
          });
      }
    },
    [activeFileId, files, setActiveFileId, loadingFileIds, clearFileLoading, requestBackendOpen],
  );

  // Remove file（关闭）：不删除条目，仅置 wasOpen=false
  const handleFileRemove = useCallback(
    (fileId: string) => {
      openingFileIdsRef.current.delete(fileId);

      // 1. Notify backend to close file and release resources
      closeFile(fileId).catch((err) =>
        logger.error('useFileManagement', `Error closing file ${fileId}:`, err),
      );

      // 2. Clean up local metadata（清除计数，重新打开时才能触发 openFile）
      clearBridgedCount(fileId);
      invalidateBookmarkCache(fileId);
      setProcessedCache((prev) => {
        const next = { ...prev };
        delete next[fileId];
        return next;
      });

      setLoadingFileIds((prev) => removeFromSet(prev, fileId));

      // 3. 文件列表保留条目，仅标记为未打开；切换激活文件
      setFiles((prev) => {
        const next = prev.map((f) => (f.id === fileId ? { ...f, wasOpen: false } : f));
        if (activeFileId === fileId) {
          const stillOpen = next.filter((f) => f.id !== fileId && f.wasOpen !== false);
          setActiveFileId(stillOpen.length > 0 ? stillOpen[0].id : null);
        }
        return next;
      });
    },
    [activeFileId, setActiveFileId],
  );

  // File closed externally (e.g. dockview panel close). 保留条目仅置 wasOpen=false。幂等。
  const handleFileClosed = useCallback((fileId: string) => {
    openingFileIdsRef.current.delete(fileId);
    const current = filesRef.current.find((f) => f.id === fileId);
    if (!current) return;
    if (current.wasOpen === false) return; // 已关闭，避免重复处理
    closeFile(fileId).catch((err) =>
      logger.error('useFileManagement', `Error closing file ${fileId}:`, err),
    );
    clearBridgedCount(fileId);
    invalidateBookmarkCache(fileId);
    setProcessedCache((prev) => {
      const next = { ...prev };
      delete next[fileId];
      return next;
    });
    setLoadingFileIds((prev) => removeFromSet(prev, fileId));
    setFiles((prev) => prev.map((f) => (f.id === fileId ? { ...f, wasOpen: false } : f)));
  }, []);

  // Add new files (unified logic)
  const addNewFiles = useCallback(
    (
      incomingFiles: { name: string; size?: number; path: string; encoding?: string }[],
      autoActivateFirst = true,
    ) => {
      if (incomingFiles.length === 0) return;

      const newFiles: FileData[] = incomingFiles.map((f, i) => {
        const fileId = `bridged-${Date.now()}-${Math.random().toString(36).substr(2, 5)}-${i}`;
        return {
          id: fileId,
          name: f.name,
          size: f.size || 0,
          lineCount: 0,
          rawCount: 0,
          layers: [],
          isBridged: true,
          path: f.path,
          encoding: f.encoding,
          wasOpen: true,
          history: { past: [], future: [] },
        };
      });

      setFiles((prev) => [...prev, ...newFiles]);

      const first = newFiles[0];
      const previousActiveId = activeFileId;
      for (const file of newFiles) {
        openingFileIdsRef.current.add(file.id);
      }
      setLoadingFileIds((prev) => {
        const next = new Set(prev);
        for (const file of newFiles) next.add(file.id);
        return next;
      });
      if (autoActivateFirst) {
        setActiveFileId(first.id);
      }

      // 多文件选择/上传：所有 wasOpen 文件都必须发起 open_file，只有第一个激活；
      // 每个文件独立处理失败/非法结果，避免其余文件停留在无会话空面板。
      for (const file of newFiles) {
        timingLog('loading.start', file.id, 'add-new');
        requestBackendOpen(file.id, file.path!, file.encoding)
          .then((result) => {
            if (result.ok) return;
            clearFileLoading(file.id);
            if (result.inspection) {
              // 非法日志不得留在工作区文件列表，也不得抢占当前激活文件
              setFiles((prev) => prev.filter((f) => f.id !== file.id));
              if (autoActivateFirst && file.id === first.id) {
                setActiveFileId(previousActiveId);
              }
              setInvalidLogFile({
                fileId: file.id,
                path: file.path || '',
                name: file.name,
                inspection: result.inspection,
              });
              return;
            }
            logger.error(
              'useFileManagement',
              `Failed to open file: ${file.path} (可能路径已变更，请重新选择文件)`,
            );
          })
          .catch((error) => {
            logger.error('useFileManagement', `Error opening file: ${file.path}`, error);
            clearFileLoading(file.id);
          });
      }
    },
    [activeFileId, setActiveFileId, clearFileLoading, requestBackendOpen],
  );

  // Open file by path (checks for duplicates)
  const handleOpenFileByPath = useCallback(
    (path: string, name: string) => {
      const existing = findExistingFileByPath(files, path, name);
      if (existing) {
        handleFileActivate(existing.id);
        return;
      }
      addNewFiles([{ name, path }], true);
    },
    [files, handleFileActivate, addNewFiles],
  );

  // WebSocket 重连后按原 fileId/path 重开缺失的后端会话
  const reopenFileForRecovery = useCallback(
    async (fileId: string, path: string): Promise<boolean> => {
      const current = filesRef.current.find((f) => f.id === fileId);
      if (!current || current.wasOpen === false) return false;
      clearBridgedCount(fileId);
      openingFileIdsRef.current.add(fileId);
      setLoadingFileIds((prev) => new Set(prev).add(fileId));
      timingLog('loading.start', fileId, 'recover');
      try {
        const ok = await openFile(fileId, current.path || path);
        if (!ok) {
          openingFileIdsRef.current.delete(fileId);
          setLoadingFileIds((prev) => removeFromSet(prev, fileId));
          logger.error('useFileManagement', `Failed to reopen file after reconnect: ${path}`);
        }
        return ok;
      } catch (error) {
        openingFileIdsRef.current.delete(fileId);
        setLoadingFileIds((prev) => removeFromSet(prev, fileId));
        logger.error('useFileManagement', `Error reopening file after reconnect: ${path}`, error);
        return false;
      }
    },
    [],
  );

  // Native file selection
  const handleNativeFileSelect = useCallback(async () => {
    try {
      if (!window.fileBridge) return;
      const paths = await selectFiles();
      if (!paths || paths.length === 0) return;

      const validFiles = paths.map((path) => ({
        name: basename(path),
        path: path,
      }));

      addNewFiles(validFiles);
    } catch (e) {
      logger.error('useFileManagement', 'Native file select error:', e);
    }
  }, [addNewFiles]);

  // Native folder selection（纯原生对话框选择，分流决策在 useFileActions.handleOpenFolder）
  // 返回 null 仅表示"未选中"（用户取消/出错/无桥接）
  const handleNativeFolderSelect = useCallback(async (): Promise<{
    path: string;
    name: string;
  } | null> => {
    try {
      if (!window.fileBridge) return null;

      const folderPath = await selectFolder();
      if (!folderPath) return null;

      const folderName = basename(folderPath);
      return { path: folderPath, name: folderName };
    } catch (e) {
      logger.error('useFileManagement', 'Native folder select error:', e);
      return null;
    }
  }, []);

  // Handle file upload via input
  const handleFileUpload = useCallback(
    (event: React.ChangeEvent<HTMLInputElement>) => {
      const rawFiles = event.target.files;
      if (!rawFiles || rawFiles.length === 0) return;
      const fileList = Array.from(rawFiles) as any[];
      event.target.value = '';

      const validFiles = fileList
        .filter((f) => f.path)
        .map((f) => ({ name: f.name, size: f.size, path: f.path }));

      addNewFiles(validFiles);
    },
    [addNewFiles],
  );

  // Handle folder upload via input
  const handleFolderUpload = useCallback(
    (event: React.ChangeEvent<HTMLInputElement>) => {
      const rawFiles = event.target.files;
      if (!rawFiles || rawFiles.length === 0) return;
      const logFiles = Array.from(rawFiles).filter((file: any) => {
        const name = String(file.name || '').toLowerCase();
        return (
          name.endsWith('.log') ||
          name.endsWith('.txt') ||
          name.endsWith('.json') ||
          name.endsWith('.gz') ||
          !name.includes('.')
        );
      }) as any[];

      const validFiles = logFiles
        .filter((f) => f.path)
        .map((f) => ({ name: f.name, size: f.size, path: f.path }));

      addNewFiles(validFiles);
    },
    [addNewFiles],
  );

  // Mark file as loaded (called from bridge callbacks)
  const markFileLoaded = useCallback((fileId: string) => {
    openingFileIdsRef.current.delete(fileId);
    setLoadingFileIds((prev) => removeFromSet(prev, fileId));
  }, []);

  /**
   * 应用 fileLoaded 信号。
   *
   * 状态更新器只做列表合并；bridged count 与激活文件在更新器之外执行，
   * 避免 StrictMode/并发渲染重放更新器时重复产生副作用。
   */
  const applyFileLoaded = useCallback(
    (fileId: string, info: FileLoadedInfo): boolean => {
      const existing = filesRef.current.find((file) => file.id === fileId);
      const isCli = fileId.startsWith('cli-');
      const opening = openingFileIdsRef.current.has(fileId);
      const allowAppend = isCli || opening;

      if (existing && existing.wasOpen === false && !allowAppend) return false;
      if (!existing && !allowAppend) return false;

      setFiles((prev) => mergeFileLoaded(prev, fileId, info, allowAppend));
      setBridgedCount(fileId, info.lineCount);
      openingFileIdsRef.current.delete(fileId);

      if (!existing || (existing.wasOpen === false && allowAppend)) {
        setActiveFileId(fileId);
      }
      return true;
    },
    [setActiveFileId],
  );

  return {
    files,
    setFiles,
    invalidLogFile,
    clearInvalidLogFile,
    activeFileId,
    activeFile,
    loadingFileIds,
    indexingFileIds,
    setIndexingFileIds,
    pendingCliFiles,
    setPendingCliFiles,
    processedCache,
    setProcessedCache,
    bridgedUpdateTrigger,
    triggerUpdate,
    setActiveFileId,
    handleFileActivate,
    handleFileRemove,
    handleFileClosed,
    addNewFiles,
    handleNativeFileSelect,
    handleNativeFolderSelect,
    handleOpenFileByPath,
    reopenFileForRecovery,
    fileInputRef,
    folderInputRef,
    handleFileUpload,
    handleFolderUpload,
    markFileLoaded,
    applyFileLoaded,
  };
}
