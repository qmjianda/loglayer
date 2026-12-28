import { describe, expect, it, vi } from 'vitest';
import { handleActivationKey, isEditableEventTarget, isSelfTargetedEvent } from './keyboard';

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
