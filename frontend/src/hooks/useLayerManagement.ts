/**
 * useLayerManagement - 图层状态与操作 Hook
 *
 * 核心功能：
 * 1. 维护当前文件的图层列表 (Layers)。
 * 2. 实现撤销/重做 (Undo/Redo) 逻辑。
 * 3. 处理图层的增删改查、拖拽排序、父子关系。
 * 4. 保存与平铺预案 (Presets)。
 */

import { logger } from '../utils/logger';
import { collectLayerSubtreeIds } from '../utils/layerTree';
import React, { useState, useCallback, useMemo, useRef, useEffect } from 'react';
import { LogLayer, LayerType, LayerPreset, LayerRegistryEntry } from '../types';
import { syncAll, getLayerRegistry } from '../bridge_client';
import { FileData } from './useFileManagement';
import { useLayerRegistry } from './useLayerRegistry';
import { STORAGE_KEYS, readJson, writeJson } from '../utils/storage';

const MAX_HISTORY = 100;
const DEFAULT_PRESET_ID = 'system-default-preset';

function isRecord(value: unknown): value is Record<string, unknown> {
  return !!value && typeof value === 'object' && !Array.isArray(value);
}

/** 单个预设图层：校验最小结构并补齐默认字段；非法条目返回 null。 */
function normalizePresetLayer(raw: unknown): LogLayer | null {
  if (!isRecord(raw)) return null;
  const { id, name, type } = raw;
  if (typeof id !== 'string' || !id) return null;
  if (typeof name !== 'string' || !name.trim()) return null;
  if (typeof type !== 'string' || !type) return null;
  return {
    ...(raw as unknown as LogLayer),
    id,
    name: name.trim(),
    type: type as LayerType,
    enabled: raw.enabled !== false,
    config: isRecord(raw.config) ? raw.config : {},
  };
}

/** localStorage 是外部输入：非数组/坏条目一律丢弃，避免进入 UI 后崩溃。 */
function normalizePresets(raw: unknown): LayerPreset[] {
  if (!Array.isArray(raw)) return [];
  const presets: LayerPreset[] = [];
  const seen = new Set<string>();
  for (const entry of raw) {
    if (!isRecord(entry)) continue;
    const { id, name } = entry;
    if (typeof id !== 'string' || !id || seen.has(id)) continue;
    if (typeof name !== 'string' || !name.trim()) continue;
    if (!Array.isArray(entry.layers)) continue;
    const layers = entry.layers
      .map(normalizePresetLayer)
      .filter((layer): layer is LogLayer => layer !== null);
    presets.push({ ...(entry as unknown as LayerPreset), id, name: name.trim(), layers });
    seen.add(id);
  }
  return presets;
}

/** 图层类型显示名简称（图层交互重设计：名称去啰嗦化） */
const LAYER_SHORT_NAMES: Record<string, string> = {
  HIGHLIGHT: '高亮',
  FILTER: '过滤',
  JSON_FIELD: 'JSON Lines 过滤',
  JSON_FIELD_HIGHLIGHT: 'JSON Lines 高亮',
  ROWTINT: '行着色',
  LEVEL: '等级',
  TIME_RANGE: '自定义时间',
  TIME_RANGE_FILTER: '时间过滤',
  RELATIVE_TIME_FILTER: '相对时间',
  RANGE: '范围',
  TRANSFORM: '转换',
  EXTRACT: '提取',
  MARK: '标记',
  PYTHON: '脚本',
  BOOKMARK: '书签',
};

export interface UseLayerManagementProps {
  activeFileId: string | null;
  activeFile: FileData | undefined;
  files: FileData[];
  setFiles: React.Dispatch<React.SetStateAction<FileData[]>>;
  searchQuery: string;
  searchConfig: { regex: boolean; caseSensitive: boolean; wholeWord?: boolean };
}

export interface UseLayerManagementReturn {
  // 图层状态
  layers: LogLayer[];
  /** 后端注册表（供过滤条按 category 识别插件图层） */
  registry: Record<string, LayerRegistryEntry>;
  selectedLayerId: string | null;
  setSelectedLayerId: (id: string | null) => void;
  past: LogLayer[][];
  future: LogLayer[][];

  // 计算属性
  layersFunctionalHash: string; // 用于判断图层配置是否发生实质性变化（过滤掉 UI 无关属性）

  // 图层操作
  updateLayers: (
    updater: LogLayer[] | ((prev: LogLayer[]) => LogLayer[]),
    skipHistory?: boolean,
  ) => void;
  addLayer: (type: LayerType, initialConfig?: any) => void;
  handleDrop: (
    draggedId: string,
    targetId: string | null,
    position: 'inside' | 'before' | 'after',
  ) => void;
  /** 启停图层：文件夹级联到子图层（数据级同步，后端 sync 按 enabled 过滤自然正确） */
  toggleLayer: (id: string) => void;
  /** 删除图层：文件夹递归删除所有后代，避免孤儿图层 */
  removeLayer: (id: string) => void;

  // 历史记录
  undo: () => void;
  redo: () => void;
  canUndo: boolean;
  canRedo: boolean;

  // 预设方案
  presets: LayerPreset[];
  handleSavePreset: () => void;
  handleSavePresetWithName: (name: string) => void;
  deletePreset: (id: string) => void;
  saveStatus: 'idle' | 'saved';
  /** 应用预设（合并语义）：同 kind 同 name 的图层启用，缺失的追加；返回 { added, enabled } */
  applyPreset: (preset: LayerPreset) => { added: number; enabled: number };
}

export function useLayerManagement({
  activeFileId,
  activeFile,
  files,
  setFiles,
  searchQuery,
  searchConfig,
}: UseLayerManagementProps): UseLayerManagementReturn {
  const [selectedLayerId, setSelectedLayerId] = useState<string | null>(null);
  const [presets, setPresets] = useState<LayerPreset[]>([]);
  const [saveStatus, setSaveStatus] = useState<'idle' | 'saved'>('idle');
  const saveStatusTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  useEffect(
    () => () => {
      if (saveStatusTimerRef.current !== null) clearTimeout(saveStatusTimerRef.current);
    },
    [],
  );

  // 图层数据派生自当前激活的文件对象
  const layers = activeFile?.layers || [];
  const past = activeFile?.history?.past || [];
  const future = activeFile?.history?.future || [];

  // 记录图层引用，用于 Effect 中进行对比
  const layersRef = useRef<LogLayer[]>(layers);
  useEffect(() => {
    layersRef.current = layers;
  }, [layers]);

  // 切换文件时清空选中，避免旧 id 残留或跨文件同 id 误选。
  useEffect(() => {
    setSelectedLayerId(null);
  }, [activeFileId]);

  // 选中图层已不存在（删除/分组连带删除/撤销重做/恢复缺失）时自动清空。
  useEffect(() => {
    if (selectedLayerId && !layers.some((layer) => layer.id === selectedLayerId)) {
      setSelectedLayerId(null);
    }
  }, [layers, selectedLayerId]);

  /**
   * 计算功能哈希。
   * 只有当图层的核心属性（ID, 启用状态, 类型, 配置, 父节点）发生变化时，哈希才会变。
   * 这用于触发后端的 Pipeline 运行，而折叠状态等 UI 变动则不会触发。
   */
  const layersFunctionalHash = useMemo(() => {
    return JSON.stringify(layers.map((l) => [l.id, l.enabled, l.groupId, l.type, l.config]));
  }, [layers]);

  // 从 LocalStorage 加载预设方案
  useEffect(() => {
    const initialPresets = readJson(STORAGE_KEYS.presets, normalizePresets, []);

    // 确保有一个系统默认预设
    let defaultPreset = initialPresets.find(
      (p) => p.id === DEFAULT_PRESET_ID || p.name === '默认' || p.name === 'Default',
    );

    if (!defaultPreset) {
      defaultPreset = {
        id: DEFAULT_PRESET_ID,
        name: '默认预设',
        layers: [
          {
            id: 'folder-1',
            name: '系统日志',
            type: LayerType.FOLDER,
            enabled: true,
            isCollapsed: false,
            config: {},
          },
          {
            id: '1',
            name: '仅限错误',
            type: LayerType.LEVEL,
            enabled: true,
            groupId: 'folder-1',
            config: { levels: ['ERROR', 'FATAL'] },
          },
        ],
      };
      initialPresets.unshift(defaultPreset);
    } else {
      defaultPreset.id = DEFAULT_PRESET_ID;
    }

    setPresets(initialPresets);
    writeJson(STORAGE_KEYS.presets, initialPresets);
  }, []);

  /**
   * 更新图层并根据需要记录历史。
   */
  const updateLayers = useCallback(
    (updater: LogLayer[] | ((prev: LogLayer[]) => LogLayer[]), skipHistory = false) => {
      if (!activeFileId) return;

      setFiles((prevFiles) =>
        prevFiles.map((file) => {
          if (file.id !== activeFileId) return file;

          const currentLayers = file.layers || [];
          const nextLayers = typeof updater === 'function' ? updater(currentLayers) : updater;

          // 历史记录逻辑：只有内容真正改变且非 skipHistory 时才记录
          let newHistory = file.history || { past: [], future: [] };
          if (!skipHistory && JSON.stringify(currentLayers) !== JSON.stringify(nextLayers)) {
            newHistory = {
              past: [...newHistory.past, currentLayers].slice(-(MAX_HISTORY - 1)),
              future: [],
            };
          }

          return { ...file, layers: nextLayers, history: newHistory };
        }),
      );
    },
    [activeFileId, setFiles],
  );

  // 撤销
  const undo = useCallback(() => {
    if (!activeFileId) return;
    setFiles((prev) =>
      prev.map((file) => {
        if (file.id !== activeFileId || !file.history || file.history.past.length === 0)
          return file;

        const previous = file.history.past[file.history.past.length - 1];
        const newPast = file.history.past.slice(0, -1);
        const newFuture = [file.layers, ...file.history.future].slice(0, MAX_HISTORY - 1);

        return {
          ...file,
          layers: previous,
          history: { past: newPast, future: newFuture },
        };
      }),
    );
  }, [activeFileId, setFiles]);

  const toggleLayer = useCallback(
    (id: string) => {
      if (!activeFileId) return;
      updateLayers((prev) => {
        const target = prev.find((l) => l.id === id);
        const nextEnabled = target ? !target.enabled : false;
        // 递归收集任意深度后代（嵌套文件夹），避免只切换直接子层。
        const affected = collectLayerSubtreeIds(prev, id);
        return prev.map((l) => (affected.has(l.id) ? { ...l, enabled: nextEnabled } : l));
      });
    },
    [activeFileId, updateLayers],
  );

  const removeLayer = useCallback(
    (id: string) => {
      if (!activeFileId) return;
      updateLayers((prev) => {
        const removed = collectLayerSubtreeIds(prev, id);
        return prev.filter((layer) => !removed.has(layer.id));
      });
    },
    [activeFileId, updateLayers],
  );

  // 重做
  const redo = useCallback(() => {
    if (!activeFileId) return;
    setFiles((prev) =>
      prev.map((file) => {
        if (file.id !== activeFileId || !file.history || file.history.future.length === 0)
          return file;

        const next = file.history.future[0];
        const newFuture = file.history.future.slice(1);
        const newPast = [...file.history.past, file.layers].slice(-(MAX_HISTORY - 1));

        return {
          ...file,
          layers: next,
          history: { past: newPast, future: newFuture },
        };
      }),
    );
  }, [activeFileId, setFiles]);

  // 获取从后端注册的所有图层类型描述
  const { registry } = useLayerRegistry();

  /**
   * 添加新图层。
   * @param type 类型 ID（如 FILTER, HIGHLIGHT 或插件 ID）
   * @param initialConfig 初始配置
   */
  const addLayer = useCallback(
    (type: LayerType | string, initialConfig: any = {}) => {
      const newId = Math.random().toString(36).substr(2, 9);
      let parentId: string | undefined = undefined;

      // 如果当前选中了某个图层，根据其类型决定新图层的父组件
      if (selectedLayerId) {
        const selected = layers.find((l) => l.id === selectedLayerId);
        if (selected?.type === LayerType.FOLDER) parentId = selected.id;
        else if (selected?.groupId) parentId = selected.groupId;
      }

      // 特殊处理：分组（文件夹）类型
      if (type === LayerType.FOLDER) {
        const newLayer: LogLayer = {
          id: newId,
          name: '新建分组',
          type: LayerType.FOLDER,
          enabled: true,
          groupId: parentId,
          isCollapsed: false,
          config: {},
        };
        updateLayers((prev) => [...prev, newLayer]);
        setSelectedLayerId(newId);
        return;
      }

      // 从 Registry 中获取默认配置（Schema）
      const entry = registry[type];
      if (!entry) {
        logger.warn('useLayerManagement', `Unknown layer type: ${type}`);
        return;
      }
      if (entry.is_system_managed) {
        logger.warn('useLayerManagement', `System-managed layer cannot be added: ${type}`);
        return;
      }

      const defaultConfig: any = {};
      entry.ui_schema.forEach((field) => {
        if (field.value !== undefined) {
          defaultConfig[field.name] = field.value;
        }
      });

      const newLayer: LogLayer = {
        id: newId,
        name: LAYER_SHORT_NAMES[type as string] ?? entry.display_name,
        type: type as LayerType,
        enabled: true,
        groupId: parentId,
        isCollapsed: false,
        config: { ...defaultConfig, ...initialConfig },
      };

      updateLayers((prev) => {
        const next = [...prev];
        // 如果添加到了某个文件夹，确保该文件夹是展开状态
        if (parentId) {
          const parentIdx = next.findIndex((l) => l.id === parentId);
          if (parentIdx >= 0) {
            next[parentIdx] = { ...next[parentIdx], isCollapsed: false };
          }
        }
        next.push(newLayer);
        return next;
      });
      setSelectedLayerId(newId);
    },
    [selectedLayerId, layers, updateLayers, registry],
  );

  /**
   * 处理图层拖拽排序。
   * 支持：移入文件夹、移至上方、移至下方。
   */
  const handleDrop = useCallback(
    (draggedId: string, targetId: string | null, position: 'inside' | 'before' | 'after') => {
      updateLayers((prev) => {
        const next = [...prev];
        const draggedIdx = next.findIndex((l) => l.id === draggedId);
        if (draggedIdx === -1) return prev;

        const targetIdx = targetId ? next.findIndex((l) => l.id === targetId) : -1;
        if (targetId && targetIdx === -1) return prev;

        // 防环检查：禁止将父节点拖入其自身的子节点中
        if (targetId) {
          let curr: string | undefined = targetId;
          while (curr) {
            if (curr === draggedId) {
              logger.warn('LayerManagement', 'Circular drop prevented');
              return prev;
            }
            curr = next.find((l) => l.id === curr)?.groupId;
          }
        }

        // 先从原位置移除
        let [draggedLayer] = next.splice(draggedIdx, 1);
        draggedLayer = { ...draggedLayer };

        // 重新计算目标位置在修改后的数组中的索引
        const currentTargetIdx = targetId ? next.findIndex((l) => l.id === targetId) : -1;

        if (position === 'inside' && targetId) {
          // 移入文件夹
          draggedLayer.groupId = targetId;
          next.splice(currentTargetIdx + 1, 0, draggedLayer);
        } else if (targetId) {
          // 移至某图层的相邻位置
          const targetLayer = next[currentTargetIdx];
          draggedLayer.groupId = targetLayer.groupId;
          const finalIdx = position === 'before' ? currentTargetIdx : currentTargetIdx + 1;
          next.splice(finalIdx, 0, draggedLayer);
        } else {
          // 移至根目录末尾
          draggedLayer.groupId = undefined;
          next.push(draggedLayer);
        }

        return next;
      });
    },
    [updateLayers],
  );

  /**
   * 保存当前的图层配置为预设（指定名称，不弹 prompt）。
   */
  const handleSavePresetWithName = useCallback(
    (presetName: string) => {
      if (!presetName.trim()) return;

      setPresets((prev) => {
        let next = [...prev];
        const existingIdx = next.findIndex(
          (p) => p.name.toLowerCase() === presetName.trim().toLowerCase(),
        );
        const newPreset = {
          id: existingIdx >= 0 ? next[existingIdx].id : Date.now().toString(),
          name: existingIdx >= 0 ? next[existingIdx].name : presetName.trim(),
          layers: JSON.parse(JSON.stringify(layers)),
        };

        if (existingIdx >= 0) next[existingIdx] = newPreset;
        else next = [newPreset, ...next];

        writeJson(STORAGE_KEYS.presets, next);
        return next;
      });

      setSaveStatus('saved');
      if (saveStatusTimerRef.current !== null) clearTimeout(saveStatusTimerRef.current);
      saveStatusTimerRef.current = setTimeout(() => {
        saveStatusTimerRef.current = null;
        setSaveStatus('idle');
      }, 1000);
    },
    [layers],
  );

  /**
   * 保存当前的图层配置为预设（prompt 输入名称）。
   */
  const handleSavePreset = useCallback(() => {
    const presetName = prompt("输入预设名称 (输入 '默认' 将更新系统设置):");
    if (!presetName) return;
    handleSavePresetWithName(presetName);
  }, [handleSavePresetWithName]);

  /** 删除预设：状态与持久化由本 hook 独占，避免其他模块直接写 localStorage。 */
  const deletePreset = useCallback((id: string) => {
    setPresets((prev) => {
      const next = prev.filter((preset) => preset.id !== id);
      writeJson(STORAGE_KEYS.presets, next);
      return next;
    });
  }, []);

  /**
   * 应用预设（合并语义）：同 kind 同 name 的图层启用，缺失的图层追加。
   * 返回 { added, enabled } 计数，供 UI 反馈。
   */
  const applyPreset = useCallback(
    (preset: LayerPreset): { added: number; enabled: number } => {
      let added = 0;
      let enabled = 0;
      const newLayers: LogLayer[] = [];
      // 预设中 FOLDER id → 应用后实际 FOLDER id 的映射，保证子图层挂在真实父节点下
      const folderIdMap = new Map<string, string>();
      // 延后解析新建图层/嵌套 FOLDER 的父节点：预设数组顺序不保证父在前
      const pendingGroups: Array<{ layer: LogLayer; oldFolderId: string | undefined }> = [];
      const presetLayers = Array.isArray(preset.layers) ? preset.layers : [];
      const registryReady = Object.keys(registry).length > 0;

      presetLayers.forEach((l) => {
        if (l.type === LayerType.FOLDER) {
          const existingFolder = layers.find(
            (el) => el.type === LayerType.FOLDER && el.name === l.name,
          );
          if (existingFolder) {
            folderIdMap.set(l.id, existingFolder.id);
            if (!existingFolder.enabled) {
              newLayers.push({ ...existingFolder, enabled: true });
            }
          } else {
            const newFolder: LogLayer = {
              ...l,
              id: Math.random().toString(36).substr(2, 9),
              enabled: true,
              groupId: undefined,
              config: JSON.parse(JSON.stringify(l.config || {})),
            };
            folderIdMap.set(l.id, newFolder.id);
            pendingGroups.push({ layer: newFolder, oldFolderId: l.groupId });
            newLayers.push(newFolder);
            added++;
          }
          return;
        }

        // registry 已加载时，旧预设中的已删除/未知类型与系统托管层不应复活；
        // registry 尚未加载时保持旧行为，避免启动早期误跳过。
        const entry = registry[l.type];
        if (registryReady && (!entry || entry.is_system_managed)) return;

        const existing = layers.find((el) => el.type === l.type && el.name === l.name);
        if (existing) {
          if (!existing.enabled) {
            newLayers.push({ ...existing, enabled: true });
          }
          enabled++;
        } else {
          const newLayer: LogLayer = {
            ...l,
            id: Math.random().toString(36).substr(2, 9),
            enabled: true,
            groupId: undefined,
            config: JSON.parse(JSON.stringify(l.config || {})),
          };
          pendingGroups.push({ layer: newLayer, oldFolderId: l.groupId });
          newLayers.push(newLayer);
          added++;
        }
      });

      pendingGroups.forEach(({ layer, oldFolderId }) => {
        layer.groupId = oldFolderId ? folderIdMap.get(oldFolderId) : undefined;
      });

      if (newLayers.length > 0) {
        updateLayers((prev) => {
          const next = prev.map((el) => {
            const upd = newLayers.find((nl) => nl.id === el.id);
            return upd ? { ...el, ...upd } : el;
          });
          const toAdd = newLayers.filter((nl) => !prev.some((el) => el.id === nl.id));
          return [...next, ...toAdd];
        });
      }

      return { added, enabled };
    },
    [layers, updateLayers],
  );

  return {
    layers,
    registry,
    selectedLayerId,
    setSelectedLayerId,
    past,
    future,
    layersFunctionalHash,
    updateLayers,
    addLayer,
    handleDrop,
    toggleLayer,
    removeLayer,
    undo,
    redo,
    canUndo: past.length > 0,
    canRedo: future.length > 0,
    presets,
    handleSavePreset,
    handleSavePresetWithName,
    deletePreset,
    applyPreset,
    saveStatus,
  };
}
