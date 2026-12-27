/** 折叠控件的可访问名称/提示文案（可见区域只显示图标/符号，不显示计数）。 */

function formatNumber(value: number): string {
  return Math.max(0, value).toLocaleString('en-US');
}

export function formatFoldRange(runStart: number, runLen: number): string {
  const start = formatNumber(runStart + 1);
  const end = formatNumber(runStart + Math.max(1, runLen));
  return start === end ? `物理行 ${start}` : `物理行 ${start}–${end}`;
}

export function foldToggleAriaLabel(runStart: number, runLen: number, expanded: boolean): string {
  const action = expanded ? '折叠' : '展开';
  return `${action}被过滤的 ${formatNumber(runLen)} 行（${formatFoldRange(runStart, runLen)}）`;
}

export function foldToggleTitle(runStart: number, runLen: number, expanded: boolean): string {
  return foldToggleAriaLabel(runStart, runLen, expanded);
}

export function foldPlaceholderLabel(runStart: number, runLen: number): string {
  return `展开被过滤的 ${formatNumber(runLen)} 行（${formatFoldRange(runStart, runLen)}）`;
}
