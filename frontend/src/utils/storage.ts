/**
 * 前端 localStorage 统一访问层。
 *
 * 背景：搜索历史曾出现两个模块用同一 key 写入不同格式（string[] 与对象数组），
 * 读取方未校验形状，最终在渲染期崩溃并导致整页黑屏。
 *
 * 约束：
 * - 所有 key 在此集中声明。一个 key 只允许一个领域模块写入，避免格式互相覆盖。
 * - readJson 的结果一律视为 unknown，由调用方传入 normalize 做结构校验/迁移。
 * - 存储不可用（隐私模式、配额不足）时记录错误并回退，不向 React 渲染链抛异常。
 */

import { logger } from './logger';
export const STORAGE_KEYS = {
  /** 所有者：hooks/useSettings */
  settings: 'loglayer_settings',
  /** 所有者：hooks/useSearchHistory */
  searchHistory: 'loglayer_search_history',
  /** 所有者：hooks/useLayerManagement */
  presets: 'loglayer_presets',
  /** 所有者：hooks/useRecentFiles */
  recentFiles: 'loglayer_recent_files',
  /** 所有者：constants/colors */
  recentColors: 'loglayer.recentColors',
  /** 所有者：components/RemotePathPicker */
  remotePickerLastPath: 'loglayer_rpp_last_path',
  /** 所有者：components/InspectorPanel */
  inspectorConfigHeight: 'loglayer.inspectorConfigHeight',
} as const;

export type StorageKey = (typeof STORAGE_KEYS)[keyof typeof STORAGE_KEYS];

export function readJson<T>(key: StorageKey, normalize: (raw: unknown) => T, fallback: T): T {
  try {
    const raw = localStorage.getItem(key);
    if (raw === null) return fallback;
    return normalize(JSON.parse(raw));
  } catch (error) {
    logger.error('Storage', `Failed to read ${key}:`, error);
    return fallback;
  }
}

export function writeJson(key: StorageKey, value: unknown): void {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch (error) {
    logger.error('Storage', `Failed to write ${key}:`, error);
  }
}

export function removeKey(key: StorageKey): void {
  try {
    localStorage.removeItem(key);
  } catch (error) {
    logger.error('Storage', `Failed to remove ${key}:`, error);
  }
}

export function readString(key: StorageKey): string | null {
  try {
    return localStorage.getItem(key);
  } catch (error) {
    logger.error('Storage', `Failed to read ${key}:`, error);
    return null;
  }
}

export function writeString(key: StorageKey, value: string): void {
  try {
    localStorage.setItem(key, value);
  } catch (error) {
    logger.error('Storage', `Failed to write ${key}:`, error);
  }
}
