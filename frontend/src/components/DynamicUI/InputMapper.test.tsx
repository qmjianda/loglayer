import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/react';
import { InputMapper } from './InputMapper';
import type { LayerUIField } from '../../types';

const boolField: LayerUIField = {
  name: 'enabled',
  type: 'bool',
  display_name: '启用',
};

const intField: LayerUIField = {
  name: 'limit',
  type: 'int',
  display_name: '数量',
  min: 1,
  max: 10,
};

const multiField: LayerUIField = {
  name: 'levels',
  type: 'multiselect',
  display_name: '级别',
  options: ['ERROR', 'WARN'],
};

describe('InputMapper 交互与可访问性', () => {
  it('布尔字段使用可见文本作为可访问名称', () => {
    const onChange = vi.fn();
    render(<InputMapper field={boolField} value={false} onChange={onChange} />);

    fireEvent.click(screen.getByRole('checkbox', { name: '启用' }));
    expect(onChange).toHaveBeenCalledWith(true);
  });

  it('数字输入清空时回退到最小值而不是 NaN', () => {
    const onChange = vi.fn();
    render(<InputMapper field={intField} value={3} onChange={onChange} />);

    fireEvent.change(screen.getByRole('spinbutton', { name: '数量' }), {
      target: { value: '' },
    });
    expect(onChange).toHaveBeenCalledWith(1);
  });

  it('多选按钮暴露 aria-pressed 并切换', () => {
    const onChange = vi.fn();
    render(<InputMapper field={multiField} value={['ERROR']} onChange={onChange} />);

    const warn = screen.getByRole('button', { name: 'WARN' });
    expect(warn.getAttribute('aria-pressed')).toBe('false');
    fireEvent.click(warn);
    expect(onChange).toHaveBeenCalledWith(['ERROR', 'WARN']);
  });

  it('未知字段类型显示中文提示', () => {
    const unknownField = {
      name: 'x',
      type: 'unknown',
      display_name: '未知',
    } as unknown as LayerUIField;
    render(<InputMapper field={unknownField} value="" onChange={vi.fn()} />);
    expect(screen.getByText('未知字段类型：unknown')).toBeTruthy();
  });
});
