/** 行窗口缓存合并与裁剪的纯函数。 */

export function mergeLineWindow<T>(
  prev: Map<number, T>,
  lines: readonly unknown[],
  start: number,
): Map<number, T> {
  const next = new Map(prev);
  lines.forEach((line, idx) => {
    if (line == null) return;
    next.set(start + idx, line as T);
  });
  return next;
}

export function applyLineWindow<T>(
  prev: Map<number, T>,
  lines: readonly unknown[],
  start: number,
  center: number,
  maxCached: number,
  clearDistance: number,
): Map<number, T> {
  const next = mergeLineWindow(prev, lines, start);
  if (next.size > maxCached) {
    for (const key of next.keys()) {
      if (Math.abs(Number(key) - center) > clearDistance) {
        next.delete(key);
      }
    }
  }
  return next;
}

export function isCompleteLineWindow(lines: readonly unknown[], expected: number): boolean {
  return lines.length === expected && !lines.some((line) => line == null);
}
