/** 行背景着色共享工具：hex 颜色 + 不透明度百分比 → rgba。 */

export const DEFAULT_TINT_OPACITY = 20;

export function normalizeTintOpacity(raw: unknown): number {
  if (raw === undefined || raw === null || raw === '') return DEFAULT_TINT_OPACITY;
  const num = typeof raw === 'number' ? raw : typeof raw === 'string' ? Number(raw) : NaN;
  if (!Number.isFinite(num)) return DEFAULT_TINT_OPACITY;
  return Math.min(100, Math.max(0, num));
}

/** hex 颜色按 opacity（百分比）转为 rgba；非 hex 保持原色避免丢失行样式 */
export function tintBackground(color: string, rawOpacity: unknown): string {
  const match = /^#([0-9a-fA-F]{3}|[0-9a-fA-F]{6})$/.exec(color.trim());
  if (!match) return color;
  const digits =
    match[1].length === 3
      ? match[1]
          .split('')
          .map((c) => c + c)
          .join('')
      : match[1];
  const r = parseInt(digits.slice(0, 2), 16);
  const g = parseInt(digits.slice(2, 4), 16);
  const b = parseInt(digits.slice(4, 6), 16);
  return `rgba(${r}, ${g}, ${b}, ${normalizeTintOpacity(rawOpacity) / 100})`;
}
