/**
 * useBridge - Core hook for backend communication via REST + WebSockets
 *
 * This hook initializes the bridge connection and provides callback registration
 * for all backend signals. Other hooks should use the callbacks to update their state.
 */

import { logger } from '../utils/logger';
import React, { useEffect, useRef, useState, useCallback } from 'react';
import { initBridge } from '../bridge_client';
import { FileBridgeAPI } from '../types';
import type { DisplayLayout } from '../generated/rpc';

// Types for bridge callbacks
export interface ConvertedFromMetadata {
  sourcePath: string;
  sourceName?: string;
  encoding?: string;
  policyId?: string;
  convertedAt?: number;
  sourceSha256?: string;
  outputSha256?: string;
  replacements?: Record<string, number>;
  recordPath?: string;
}

export interface FileLoadedInfo {
  name: string;
  size: number;
  lineCount: number;
  path?: string;
  encoding?: string;
  encodingLabel?: string;
  encodingSource?: string;
  jsonLines?: boolean;
  jsonFieldPaths?: string[];
  jsonFieldValues?: Record<string, string[]>;
  displayLayout?: DisplayLayout;
  isConverted?: boolean;
  convertedFrom?: ConvertedFromMetadata;
}

function normalizeConvertedFrom(value: unknown): ConvertedFromMetadata | undefined {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return undefined;
  const record = value as Record<string, unknown>;
  if (typeof record.sourcePath !== 'string' || !record.sourcePath) return undefined;
  return {
    sourcePath: record.sourcePath,
    sourceName: typeof record.sourceName === 'string' ? record.sourceName : undefined,
    encoding: typeof record.encoding === 'string' ? record.encoding : undefined,
    policyId: typeof record.policyId === 'string' ? record.policyId : undefined,
    convertedAt:
      typeof record.convertedAt === 'number' && Number.isFinite(record.convertedAt)
        ? record.convertedAt
        : undefined,
    sourceSha256: typeof record.sourceSha256 === 'string' ? record.sourceSha256 : undefined,
    outputSha256: typeof record.outputSha256 === 'string' ? record.outputSha256 : undefined,
    replacements:
      record.replacements && typeof record.replacements === 'object'
        ? Object.fromEntries(
            Object.entries(record.replacements as Record<string, unknown>).filter(
              (entry): entry is [string, number] => typeof entry[1] === 'number',
            ),
          )
        : undefined,
    recordPath: typeof record.recordPath === 'string' ? record.recordPath : undefined,
  };
}

export interface PipelineResult {
  fileId: string;
  newTotal: number;
  matchCount: number;
}

export interface LayerStats {
  [layerId: string]: {
    count: number;
    distribution: number[];
  };
}

export interface OperationStatus {
  op: string;
  progress: number;
  error?: string;
}

export interface BridgeCallbacks {
  onFileLoaded?: (fileId: string, info: FileLoadedInfo) => void;
  onPipelineFinished?: (
    fileId: string,
    newTotal: number,
    matchCount: number,
    displayLayout?: DisplayLayout,
  ) => void;
  onStatsFinished?: (fileId: string, stats: LayerStats) => void;
  onOperationStarted?: (fileId: string, op: string) => void;
  onOperationProgress?: (fileId: string, op: string, progress: number) => void;
  onOperationError?: (fileId: string, op: string, message: string) => void;
  onPendingFilesCount?: (count: number) => void;
  onWorkspaceOpened?: (path: string) => void;
}

export interface UseBridgeReturn {
  bridgeReady: boolean;
  bridgeApi: FileBridgeAPI | null;
  activeFileIdRef: React.MutableRefObject<string | null>;
  setActiveFileId: (fileId: string | null) => void;
}

// 模块级防重标志：StrictMode 双挂载/effect 重入时，同一桥实例只注册一次信号回调
const registeredSignals = new Set<FileBridgeAPI>();

export function useBridge(callbacks: BridgeCallbacks): UseBridgeReturn {
  const [bridgeReady, setBridgeReady] = useState(false);
  const [bridgeApi, setBridgeApi] = useState<FileBridgeAPI | null>(null);
  const activeFileIdRef = useRef<string | null>(null);

  // Store callbacks in refs to avoid re-initializing bridge on callback changes
  const callbacksRef = useRef(callbacks);
  callbacksRef.current = callbacks;

  const setActiveFileId = useCallback((fileId: string | null) => {
    activeFileIdRef.current = fileId;
  }, []);

  // Initialize Bridge - runs only once on mount
  // StrictMode 开发模式会双挂载 effect：initBridge().then 里的 connect 若重复执行，
  // 同一回调会被注册两遍（实测每个信号回调执行 2 次）。用模块级标志防重 + cleanup 断开。
  useEffect(() => {
    let disposed = false;
    let apiInstance: FileBridgeAPI | null = null;

    const onFileLoaded = (fileId: string, rawInfo: any) => {
      try {
        const info = typeof rawInfo === 'string' ? JSON.parse(rawInfo) : rawInfo;
        if (info && typeof info === 'object') {
          info.convertedFrom = normalizeConvertedFrom(info.convertedFrom);
          if (!info.convertedFrom) info.isConverted = false;
        }
        callbacksRef.current.onFileLoaded?.(fileId, info);
      } catch (e) {
        logger.error('useBridge', 'Failed to parse fileLoaded info:', e);
      }
    };
    const onPipelineFinished = (
      fileId: string,
      newTotal: number,
      matchCount: number,
      displayLayout?: DisplayLayout,
    ) => {
      callbacksRef.current.onPipelineFinished?.(fileId, newTotal, matchCount, displayLayout);
    };
    const onStatsFinished = (fileId: string, statsJson: string) => {
      try {
        const stats = typeof statsJson === 'string' ? JSON.parse(statsJson) : statsJson;
        callbacksRef.current.onStatsFinished?.(fileId, stats);
      } catch (e) {
        logger.error('useBridge', 'Stats parse error:', e);
      }
    };
    const onOperationStarted = (fileId: string, op: string) => {
      callbacksRef.current.onOperationStarted?.(fileId, op);
    };
    const onOperationProgress = (fileId: string, op: string, progress: number) => {
      callbacksRef.current.onOperationProgress?.(fileId, op, progress);
    };
    const onOperationError = (fileId: string, op: string, message: string) => {
      callbacksRef.current.onOperationError?.(fileId, op, message);
    };
    const onPendingFilesCount = (count: number) => {
      callbacksRef.current.onPendingFilesCount?.(count);
    };
    const onWorkspaceOpened = (path: string) => {
      callbacksRef.current.onWorkspaceOpened?.(path);
    };

    const connects: Array<[string, (...args: any[]) => void]> = [
      ['fileLoaded', onFileLoaded],
      ['pipelineFinished', onPipelineFinished],
      ['statsFinished', onStatsFinished],
      ['operationStarted', onOperationStarted],
      ['operationProgress', onOperationProgress],
      ['operationError', onOperationError],
      ['pendingFilesCount', onPendingFilesCount],
      ['workspaceOpened', onWorkspaceOpened],
    ];

    initBridge().then((api) => {
      if (!api || disposed) return;
      if (registeredSignals.has(api)) {
        setBridgeApi(api);
        setBridgeReady(true);
        return;
      }
      registeredSignals.add(api);
      apiInstance = api;
      connects.forEach(([name, cb]) => (api as any)[name]?.connect?.(cb));
      setBridgeApi(api);

      // Notify backend that frontend is ready
      api.ready();
      setBridgeReady(true);
    });

    return () => {
      disposed = true;
      if (apiInstance) {
        connects.forEach(([name, cb]) => (apiInstance as any)[name]?.disconnect?.(cb));
        registeredSignals.delete(apiInstance);
        apiInstance = null;
      }
    };
  }, []); // Initialize only once

  return {
    bridgeReady,
    bridgeApi,
    activeFileIdRef,
    setActiveFileId,
  };
}
