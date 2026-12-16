/**
 * useBackendRecovery - WebSocket 重连后的后端会话对账恢复
 *
 * 后端重启会丢失内存中的文件会话，但前端仍保留打开文件、标签、图层与
 * per-tab 搜索状态。重连时只重开“前端打开但后端缺失”的文件，并在
 * fileLoaded 后用当前图层/搜索配置重新 syncAll，不引入后端会话持久化。
 */
import { useEffect, useRef } from 'react';
import { getOpenFileIds, syncAll } from '../bridge_client';
import type { FileBridgeAPI } from '../types';
import type { FileData } from './useFileManagement';
import { panelIdForFile } from '../utils';
import { useSearchStore } from '../store/searchStore';

export interface RecoverySearchPayload {
  query: string;
  regex: boolean;
  caseSensitive: boolean;
  wholeWord: boolean;
  mode: 'highlight' | 'filter';
}

export interface UseBackendRecoveryOptions {
  bridgeApi: FileBridgeAPI | null;
  files: FileData[];
  reopenFile: (fileId: string, path: string) => Promise<boolean>;
}

/** 按文件对应的面板 id 读取当前 per-tab 搜索配置，作为重连 syncAll 载荷。 */
export function buildRecoverySearchPayload(file: FileData): RecoverySearchPayload | null {
  if (!file.path) return null;
  const panelId = panelIdForFile(file.path);
  const tab = useSearchStore.getState().tabs[panelId];
  if (!tab || !tab.query) return null;
  return {
    query: tab.query,
    regex: Boolean(tab.config.regex),
    caseSensitive: Boolean(tab.config.caseSensitive),
    wholeWord: Boolean(tab.config.wholeWord ?? false),
    mode: tab.config.mode ?? 'highlight',
  };
}

export function useBackendRecovery({
  bridgeApi,
  files,
  reopenFile,
}: UseBackendRecoveryOptions): void {
  const filesRef = useRef(files);
  filesRef.current = files;
  const reopenRef = useRef(reopenFile);
  reopenRef.current = reopenFile;
  const recoveringRef = useRef<Set<string>>(new Set());
  const inFlightRef = useRef(false);

  useEffect(() => {
    if (!bridgeApi) return;
    let disposed = false;

    const onFileLoaded = (fileId: string) => {
      if (!recoveringRef.current.has(fileId)) return;
      recoveringRef.current.delete(fileId);
      const file = filesRef.current.find((item) => item.id === fileId);
      if (!file || !file.path) return;
      syncAll(fileId, file.layers, buildRecoverySearchPayload(file));
    };

    const recover = async () => {
      if (inFlightRef.current) return;
      inFlightRef.current = true;
      try {
        const backendIds = await getOpenFileIds();
        if (disposed || backendIds === null) return;
        const known = new Set(backendIds);
        const missing = filesRef.current.filter(
          (file) =>
            file.wasOpen !== false &&
            Boolean(file.path) &&
            !known.has(file.id) &&
            !recoveringRef.current.has(file.id),
        );
        for (const file of missing) {
          if (disposed) return;
          recoveringRef.current.add(file.id);
          try {
            const ok = await reopenRef.current(file.id, file.path as string);
            if (!ok) recoveringRef.current.delete(file.id);
          } catch {
            recoveringRef.current.delete(file.id);
          }
        }
      } finally {
        inFlightRef.current = false;
      }
    };

    const onReconnected = () => {
      void recover();
    };

    bridgeApi.reconnected.connect(onReconnected);
    bridgeApi.fileLoaded.connect(onFileLoaded);
    return () => {
      disposed = true;
      bridgeApi.reconnected.disconnect(onReconnected);
      bridgeApi.fileLoaded.disconnect(onFileLoaded);
    };
  }, [bridgeApi]);
}
