/**
 * 全局快捷键目标判断工具。
 *
 * 文本输入/可编辑控件内，全局快捷键（撤销/跳转/书签等）应让位给控件自身行为。
 */
export function isEditableEventTarget(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null;
  if (!el) return false;
  if (el.isContentEditable) return true;
  const tag = typeof el.tagName === 'string' ? el.tagName.toUpperCase() : '';
  if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return true;
  return typeof el.closest === 'function'
    ? Boolean(el.closest('input, textarea, select, [contenteditable="true"]'))
    : false;
}
