/**
 * 全局快捷键目标判断工具。
 *
 * 文本输入/可编辑控件内，全局快捷键（撤销/跳转/书签等）应让位给控件自身行为。
 */
import type { KeyboardEvent as ReactKeyboardEvent } from 'react';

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

/**
 * 判断键盘事件是否由当前元素自身触发；嵌套子元素冒泡的事件返回 false，
 * 避免容器级键盘处理器重复响应子节点按键。
 */
export function isSelfTargetedEvent(
  event: Pick<ReactKeyboardEvent, 'target' | 'currentTarget'>,
): boolean {
  return event.target === event.currentTarget;
}

/**
 * 可交互 div 的键盘激活：仅响应 Enter/Space，并忽略嵌套可交互子元素冒泡的按键。
 */
export function handleActivationKey(
  event: Pick<ReactKeyboardEvent, 'key' | 'target' | 'currentTarget' | 'preventDefault'>,
  action: () => void,
): void {
  if (!isSelfTargetedEvent(event)) return;
  if (event.key !== 'Enter' && event.key !== ' ') return;
  event.preventDefault();
  action();
}
