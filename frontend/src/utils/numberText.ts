/**
 * 十进制有限数值文本解析（图层配置校验、JSON 字段高亮渲染器共用）。
 *
 * 科学计数法在 JS/Rust 中可能溢出为正负无穷（如 `1e999`）：数值比较与校验必须
 * 统一拒绝非有限结果，避免后端把无穷大阈值当作有效比较值或前后端提示漂移。
 */
const FINITE_NUMBER_TEXT = /^[+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?$/;

export function parseFiniteNumberText(raw: string): number | null {
  const text = raw.trim();
  if (!text || !FINITE_NUMBER_TEXT.test(text)) return null;
  const value = Number(text);
  return Number.isFinite(value) ? value : null;
}
