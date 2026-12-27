import type { ProcessedCache } from '../hooks/useFileManagement';

export type LayerStatMap = NonNullable<ProcessedCache['layerStats']>;

/** 用最新宿主统计快照整体替换该文件 layerStats，清除已移除图层/已清空搜索的陈旧键。 */
export function applyStatsFinished(
  prev: Record<string, ProcessedCache>,
  fileId: string,
  stats: LayerStatMap,
): Record<string, ProcessedCache> {
  return {
    ...prev,
    [fileId]: {
      ...(prev[fileId] || { layerStats: {}, searchMatchCount: 0 }),
      layerStats: { ...stats },
    },
  };
}
