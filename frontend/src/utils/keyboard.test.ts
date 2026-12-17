import { describe, expect, it } from 'vitest';
import { isEditableEventTarget } from './keyboard';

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
