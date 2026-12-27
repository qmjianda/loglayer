import type { DisplayLayout } from '../generated/rpc';

/** 文件对象上携带的显示布局字段（折叠/展开几何与修订号）。 */
export interface DisplayLayoutFields {
  displayCount?: number;
  hiddenRunCount?: number;
  expandedRunCount?: number;
  layoutRevision?: number;
}

/** 将宿主返回的显示布局字段合并到文件对象（无布局时保持原对象）。 */
export function applyDisplayLayoutFields<T extends DisplayLayoutFields>(
  file: T,
  layout: DisplayLayout | null | undefined,
): T {
  if (!layout) return file;
  return {
    ...file,
    displayCount: layout.displayLen,
    hiddenRunCount: layout.hiddenRunCount,
    expandedRunCount: layout.expandedRunCount,
    layoutRevision: layout.layoutRevision,
  };
}

/**
 * 按布局修订号单调应用宿主显示布局到文件列表。
 * 目标文件不存在、修订号倒退或字段完全一致时返回原数组引用。
 */
export function applyDisplayLayoutToFiles<T extends { id: string } & DisplayLayoutFields>(
  files: T[],
  fileId: string,
  layout: DisplayLayout,
): T[] {
  const index = files.findIndex((item) => item.id === fileId);
  if (index === -1) return files;
  const file = files[index];
  const currentRevision = file.layoutRevision ?? 0;
  if (layout.layoutRevision < currentRevision) return files;
  if (
    file.displayCount === layout.displayLen &&
    file.hiddenRunCount === layout.hiddenRunCount &&
    file.expandedRunCount === layout.expandedRunCount &&
    file.layoutRevision === layout.layoutRevision
  ) {
    return files;
  }
  const next = [...files];
  next[index] = applyDisplayLayoutFields(file, layout);
  return next;
}
