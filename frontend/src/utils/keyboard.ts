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

const MENU_ITEM_SELECTOR = '[role="menuitem"]:not([disabled]):not([aria-disabled="true"])';

/** 按文档顺序收集菜单容器内的可操作菜单项（跳过禁用/隐藏项）。 */
export function getMenuItems(container: HTMLElement | null): HTMLElement[] {
  if (!container) return [];
  return Array.from(container.querySelectorAll<HTMLElement>(MENU_ITEM_SELECTOR)).filter(
    (el) => !el.hasAttribute('hidden') && el.getAttribute('aria-hidden') !== 'true',
  );
}

/**
 * 弹出菜单共享键盘防线：Tab/Shift+Tab 在容器内循环聚焦；↑/↓ 循环移动，
 * Home/End 跳到首/末菜单项（WAI-ARIA menu 模式 roving focus）。
 */
export function handleMenuKeyDown(
  event: Pick<ReactKeyboardEvent, 'key' | 'shiftKey' | 'preventDefault'>,
  container: HTMLElement | null,
): boolean {
  if (trapTabFocus(event, container)) return true;
  if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) return false;
  const items = getMenuItems(container);
  if (items.length === 0) return false;
  event.preventDefault();
  const current = items.indexOf(document.activeElement as HTMLElement);
  let next: number;
  if (event.key === 'ArrowDown') {
    next = current < 0 ? 0 : (current + 1) % items.length;
  } else if (event.key === 'ArrowUp') {
    next = current < 0 ? items.length - 1 : (current - 1 + items.length) % items.length;
  } else if (event.key === 'Home') {
    next = 0;
  } else {
    next = items.length - 1;
  }
  items[next]?.focus();
  return true;
}

/**
 * 同步 roving tabIndex：容器内仅当前激活菜单项 tabIndex=0，其余为 -1；
 * 激活项不在容器内时回退首项，保证菜单始终只有一个 Tab 停靠点。
 */
export function syncRovingTabIndex(
  container: HTMLElement | null,
  active: Element | null = document.activeElement,
): void {
  const items = getMenuItems(container);
  if (items.length === 0) return;
  const target = items.includes(active as HTMLElement) ? (active as HTMLElement) : items[0];
  for (const item of items) {
    item.tabIndex = item === target ? 0 : -1;
  }
}

const FOCUSABLE_SELECTOR = [
  'button:not([disabled])',
  'a[href]',
  'input:not([disabled])',
  'select:not([disabled])',
  'textarea:not([disabled])',
  '[tabindex]:not([tabindex="-1"])',
].join(', ');

/** 按文档顺序收集容器内可参与 Tab 顺序的可聚焦控件（含嵌套子菜单项）。 */
export function getFocusableElements(container: HTMLElement | null): HTMLElement[] {
  if (!container) return [];
  return Array.from(container.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR)).filter(
    (el) => !el.hasAttribute('hidden') && el.getAttribute('aria-hidden') !== 'true',
  );
}

/**
 * 弹出菜单 Tab/Shift+Tab 焦点循环防线：焦点仅在容器内可聚焦控件间移动，
 * 避免菜单打开时焦点逃逸到页面其他区域后方向键/Escape 失效。
 */
export function trapTabFocus(
  event: Pick<ReactKeyboardEvent, 'key' | 'shiftKey' | 'preventDefault'>,
  container: HTMLElement | null,
): boolean {
  if (event.key !== 'Tab') return false;
  const focusables = getFocusableElements(container);
  if (focusables.length === 0) return false;
  event.preventDefault();
  const current = focusables.indexOf(document.activeElement as HTMLElement);
  const delta = event.shiftKey ? -1 : 1;
  const next =
    current < 0
      ? event.shiftKey
        ? focusables.length - 1
        : 0
      : (current + delta + focusables.length) % focusables.length;
  focusables[next]?.focus();
  return true;
}
