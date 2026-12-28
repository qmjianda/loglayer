import { describe, expect, it, vi } from 'vitest';
import {
  getFocusableElements,
  handleActivationKey,
  isEditableEventTarget,
  isSelfTargetedEvent,
  trapTabFocus,
} from './keyboard';

describe('isEditableEventTarget', () => {
  it('识别输入、文本域、下拉与 contentEditable 目标', () => {
    for (const tag of ['input', 'textarea', 'select']) {
      expect(isEditableEventTarget(document.createElement(tag))).toBe(true);
    }
    const editable = document.createElement('div');
    Object.defineProperty(editable, 'isContentEditable', { value: true });
    expect(isEditableEventTarget(editable)).toBe(true);

    const nested = document.createElement('span');
    const wrapper = document.createElement('div');
    wrapper.setAttribute('contenteditable', 'true');
    wrapper.appendChild(nested);
    // jsdom 不实现 closest 对未挂载节点的父链查询时，挂载后验证
    document.body.appendChild(wrapper);
    try {
      expect(isEditableEventTarget(nested)).toBe(true);
    } finally {
      wrapper.remove();
    }
  });

  it('普通元素与空目标不视为可编辑', () => {
    expect(isEditableEventTarget(document.createElement('div'))).toBe(false);
    expect(isEditableEventTarget(null)).toBe(false);
  });
});

describe('isSelfTargetedEvent', () => {
  it('仅当前目标自身触发时返回 true，嵌套子元素冒泡返回 false', () => {
    const currentTarget = document.createElement('div');
    const child = document.createElement('span');
    expect(isSelfTargetedEvent({ target: currentTarget, currentTarget })).toBe(true);
    expect(isSelfTargetedEvent({ target: child, currentTarget })).toBe(false);
  });
});

describe('handleActivationKey', () => {
  const event = (key: string, nested = false) => {
    const target = document.createElement('span');
    const currentTarget = document.createElement('div');
    return {
      key,
      target: nested ? target : currentTarget,
      currentTarget,
      preventDefault: vi.fn(),
    };
  };

  it('Enter/Space 触发动作并阻止默认行为', () => {
    for (const key of ['Enter', ' ']) {
      const action = vi.fn();
      const e = event(key);
      handleActivationKey(e, action);
      expect(action).toHaveBeenCalledTimes(1);
      expect(e.preventDefault).toHaveBeenCalledTimes(1);
    }
  });

  it('其它按键与嵌套子元素冒泡不触发动作', () => {
    const action = vi.fn();
    const otherKey = event('Escape');
    handleActivationKey(otherKey, action);
    expect(otherKey.preventDefault).not.toHaveBeenCalled();

    const nested = event('Enter', true);
    handleActivationKey(nested, action);
    expect(action).not.toHaveBeenCalled();
    expect(nested.preventDefault).not.toHaveBeenCalled();
  });
});

describe('getFocusableElements / trapTabFocus', () => {
  it('收集容器内可聚焦控件（含嵌套子项）并跳过禁用控件', () => {
    const root = document.createElement('div');
    const a = document.createElement('button');
    const nested = document.createElement('div');
    const b = document.createElement('button');
    const disabled = document.createElement('button');
    disabled.disabled = true;
    const hidden = document.createElement('button');
    hidden.setAttribute('hidden', '');
    nested.appendChild(b);
    root.append(a, nested, disabled, hidden);
    document.body.appendChild(root);
    try {
      expect(getFocusableElements(root)).toEqual([a, b]);
      expect(getFocusableElements(null)).toEqual([]);
    } finally {
      root.remove();
    }
  });

  it('Tab/Shift+Tab 在容器内循环聚焦并仅拦截 Tab', () => {
    const root = document.createElement('div');
    const a = document.createElement('button');
    const b = document.createElement('button');
    const nested = document.createElement('div');
    const c = document.createElement('button');
    nested.appendChild(c);
    root.append(a, b, nested);
    document.body.appendChild(root);
    try {
      a.focus();
      const forward = { key: 'Tab', shiftKey: false, preventDefault: vi.fn() };
      expect(trapTabFocus(forward, root)).toBe(true);
      expect(forward.preventDefault).toHaveBeenCalledTimes(1);
      expect(document.activeElement).toBe(b);

      trapTabFocus({ key: 'Tab', shiftKey: false, preventDefault: vi.fn() }, root);
      expect(document.activeElement).toBe(c);

      trapTabFocus({ key: 'Tab', shiftKey: false, preventDefault: vi.fn() }, root);
      expect(document.activeElement).toBe(a);

      trapTabFocus({ key: 'Tab', shiftKey: true, preventDefault: vi.fn() }, root);
      expect(document.activeElement).toBe(c);

      const other = { key: 'Enter', shiftKey: false, preventDefault: vi.fn() };
      expect(trapTabFocus(other, root)).toBe(false);
      expect(other.preventDefault).not.toHaveBeenCalled();
    } finally {
      root.remove();
    }
  });
});
