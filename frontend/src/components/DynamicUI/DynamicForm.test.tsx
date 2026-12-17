import { describe, expect, it, vi } from 'vitest';
import { cleanup, render, screen } from '@testing-library/react';
import { DynamicForm } from './DynamicForm';
import type { LayerRegistryEntry, LayerType } from '../../types';

const jsonRegistry: LayerRegistryEntry = {
  type: 'JSON_FIELD' as LayerType,
  display_name: 'JSON Lines 字段过滤',
  description: '',
  icon: 'json',
  is_builtin: true,
  ui_schema: [
    { name: 'field', type: 'str', display_name: '字段路径', value: '', info: '点路径' },
    {
      name: 'operator',
      type: 'dropdown',
      display_name: '运算符',
      value: 'equals',
      options: [
        { label: '等于', value: 'equals' },
        { label: '存在', value: 'exists' },
      ],
    },
    { name: 'value', type: 'str', display_name: '匹配值', value: '', info: 'gt/lt 按数值解析' },
    { name: 'ignoreCase', type: 'bool', display_name: '忽略大小写', value: false },
  ],
};

describe('DynamicForm JSON 字段表单紧凑布局', () => {
  it('非 exists 运算符显示字段路径、运算符与匹配值并可访问', () => {
    render(
      <DynamicForm
        registryEntry={jsonRegistry}
        config={{ field: 'name', operator: 'equals', value: 'loglayer' }}
        onUpdate={vi.fn()}
      />,
    );
    expect(screen.getByLabelText('字段路径')).toBeTruthy();
    expect(screen.getByLabelText('运算符')).toBeTruthy();
    expect((screen.getByLabelText('匹配值') as HTMLInputElement).value).toBe('loglayer');
    expect(screen.getByLabelText('忽略大小写')).toBeTruthy();
  });

  it('exists 隐藏匹配值输入，切换回其他运算符后恢复', () => {
    const { rerender } = render(
      <DynamicForm
        registryEntry={jsonRegistry}
        config={{ field: 'name', operator: 'exists', value: '' }}
        onUpdate={vi.fn()}
      />,
    );
    expect(screen.queryByLabelText('匹配值')).toBeNull();

    rerender(
      <DynamicForm
        registryEntry={jsonRegistry}
        config={{ field: 'name', operator: 'contains', value: 'log' }}
        onUpdate={vi.fn()}
      />,
    );
    expect((screen.getByLabelText('匹配值') as HTMLInputElement).value).toBe('log');
    cleanup();
  });
});
