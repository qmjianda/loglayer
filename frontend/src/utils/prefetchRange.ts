/**
 * 静态对称预取区间计算。
 *
 * 返回「区间起点 ± M」且 clamp 到 [0, totalLines) 的连续行区间 { start, end }。
 * 无方向、无速度、无动态——成熟参照 AG Grid cacheBlockSize（按需拉取一块）。
 *
 * @param top        区间起点（视口顶部可见行 / 渲染窗口起点，逻辑坐标）
 * @param span       区间跨度（视口可见行数 / 渲染窗口大小）
 * @param M          预取余量（行，配置常量 LOG_VIEWER.PREFETCH_BUFFER）
 * @param totalLines 总行数
 */
export function computePrefetchRange(
  top: number,
  span: number,
  M: number,
  totalLines: number,
): { start: number; end: number } {
  const start = Math.max(0, top - M);
  const end = Math.min(totalLines, top + span + M);
  return { start, end };
}

/** 左闭右开的行索引区间。 */
export interface LineRange {
  start: number;
  end: number;
}

/**
 * 有效版本缓存缺口：staleKeys 中的旧版本占位行视为缺失。
 *
 * 返回按行号升序、连续、左闭右开的缺失区间；负坐标按非负行域裁剪，
 * `end <= start` 返回空列表，不修改输入。
 */
export function computeValidMissingRanges(
  rows: ReadonlyMap<number, unknown>,
  staleKeys: ReadonlySet<number>,
  start: number,
  end: number,
): LineRange[] {
  const from = Math.max(0, start);
  const to = Math.max(0, end);
  if (to <= from) return [];
  const gaps: LineRange[] = [];
  let gapStart: number | null = null;
  for (let i = from; i < to; i++) {
    const valid = rows.has(i) && !staleKeys.has(i);
    if (!valid) {
      if (gapStart === null) gapStart = i;
    } else if (gapStart !== null) {
      gaps.push({ start: gapStart, end: i });
      gapStart = null;
    }
  }
  if (gapStart !== null) gaps.push({ start: gapStart, end: to });
  return gaps;
}

/** 规范化区间列表：非负裁剪、丢弃空区间、升序合并重叠与相邻段。 */
function normalizeRanges(ranges: readonly LineRange[]): LineRange[] {
  const cleaned: LineRange[] = [];
  for (const range of ranges) {
    const start = Math.max(0, range.start);
    const end = Math.max(0, range.end);
    if (end <= start) continue;
    cleaned.push({ start, end });
  }
  cleaned.sort((a, b) => a.start - b.start || a.end - b.end);
  const merged: LineRange[] = [];
  for (const range of cleaned) {
    const last = merged[merged.length - 1];
    if (last && range.start <= last.end) {
      if (range.end > last.end) last.end = range.end;
    } else {
      merged.push({ start: range.start, end: range.end });
    }
  }
  return merged;
}

/**
 * 区间差集：返回 union(ranges) \ union(blocked)。
 *
 * 结果升序、互不重叠、不相邻、无空区间与负值；不修改输入。
 * 用于从缺口列表中扣除当前在途请求区间，避免重复请求。
 */
export function subtractRanges(
  ranges: readonly LineRange[],
  blocked: readonly LineRange[],
): LineRange[] {
  const base = normalizeRanges(ranges);
  const cuts = normalizeRanges(blocked);
  if (base.length === 0) return [];
  if (cuts.length === 0) return base;
  const result: LineRange[] = [];
  let cutIndex = 0;
  for (const range of base) {
    while (cutIndex < cuts.length && cuts[cutIndex].end <= range.start) cutIndex++;
    let cursor = range.start;
    for (let i = cutIndex; i < cuts.length && cuts[i].start < range.end; i++) {
      const cut = cuts[i];
      if (cut.start > cursor) {
        result.push({ start: cursor, end: Math.min(cut.start, range.end) });
      }
      cursor = Math.max(cursor, cut.end);
      if (cursor >= range.end) break;
    }
    if (cursor < range.end) result.push({ start: cursor, end: range.end });
  }
  return normalizeRanges(result);
}

/**
 * 缺口对账：给定已缓存行号集合与渲染窗口，返回最小缺失子区间列表。
 * 用于 [windowStart, windowEnd) 覆盖校验（D2）。
 * 区间合并为连续段，左闭右开。
 */
export function computeMissingRanges(
  cached: Set<number> | Map<number, unknown> | Iterable<number>,
  windowStart: number,
  windowEnd: number,
): Array<{ start: number; end: number }> {
  const hit =
    cached instanceof Set ? cached : new Set(cached instanceof Map ? cached.keys() : cached);
  const gaps: Array<{ start: number; end: number }> = [];
  let gapStart: number | null = null;
  for (let i = windowStart; i < windowEnd; i++) {
    if (!hit.has(i)) {
      if (gapStart === null) gapStart = i;
    } else {
      if (gapStart !== null) {
        gaps.push({ start: gapStart, end: i });
        gapStart = null;
      }
    }
  }
  if (gapStart !== null) gaps.push({ start: gapStart, end: windowEnd });
  return gaps;
}
