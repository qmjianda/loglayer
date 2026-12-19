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

  it('范围字段配置值为 0 时滑块与读数保持 0，而不是回退到 100', () => {
    const rangeField: LayerUIField = {
      name: 'opacity',
      type: 'range',
      display_name: '不透明度',
      min: 0,
      max: 100,
      value: 100,
    };
    render(<InputMapper field={rangeField} value={0} onChange={vi.fn()} />);
    const slider = screen.getByRole('slider', { name: '不透明度' }) as HTMLInputElement;
    expect(slider.value).toBe('0');
    expect(screen.getByText('0%')).toBeTruthy();
  });

  it('范围字段缺值时采用图层默认值而非固定 100，并夹取到 min/max', () => {
    const rangeField: LayerUIField = {
      name: 'opacity',
      type: 'range',
      display_name: '行背景不透明度',
      min: 5,
      max: 50,
      value: 20,
    };
    const { rerender } = render(
      <InputMapper field={rangeField} value={undefined} onChange={vi.fn()} />,
    );
    const slider = screen.getByRole('slider', { name: '行背景不透明度' }) as HTMLInputElement;
    expect(slider.value).toBe('20');
    expect(screen.getByText('20%')).toBeTruthy();

    rerender(<InputMapper field={rangeField} value={999} onChange={vi.fn()} />);
    expect(slider.value).toBe('50');
    expect(screen.getByText('50%')).toBeTruthy();
  });

  it('颜色字段缺省使用 schema 默认色，脏值不崩溃', () => {
    const colorField: LayerUIField = {
      name: 'color',
      type: 'color',
      display_name: '背景颜色',
      value: '#ef4444',
    };
    const { rerender } = render(
      <InputMapper field={colorField} value={undefined} onChange={vi.fn()} />,
    );
    expect(screen.getByDisplayValue('#EF4444')).toBeTruthy();

    expect(() =>
      rerender(
        <InputMapper
          field={colorField}
          value={{ broken: true } as unknown as string}
          onChange={vi.fn()}
        />,
      ),
    ).not.toThrow();
    expect(screen.getByDisplayValue('#EF4444')).toBeTruthy();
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
