/** 滚动位置记忆：跨 LogViewer 重挂载恢复进度，按 key 有界 LRU。 */

const SCROLL_MEMORY_LIMIT = 256;
const scrollMemory = new Map<string, number>();

export function rememberScrollPosition(key: string | undefined, scrollTop: number): void {
  if (!key) return;
  // 重复 key 先删后插，保持 Map 插入序 = 最近使用序
  scrollMemory.delete(key);
  scrollMemory.set(key, scrollTop);
  while (scrollMemory.size > SCROLL_MEMORY_LIMIT) {
    const oldest = scrollMemory.keys().next().value;
    if (oldest === undefined) break;
    scrollMemory.delete(oldest);
  }
}

export function readScrollPosition(key: string | undefined): number | undefined {
  if (!key) return undefined;
  return scrollMemory.get(key);
}

/** 测试用：清空全部记录。 */
export function clearScrollMemory(): void {
  scrollMemory.clear();
}
