import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { InspectorJsonFields } from './InspectorJsonFields';

afterEach(cleanup);

describe('InspectorJsonFields', () => {
  it('渲染字段路径按钮并回调选中字段', () => {
    const onSelectField = vi.fn();
    render(
      <InspectorJsonFields fieldPaths={['level', 'user.name']} onSelectField={onSelectField} />,
    );

    expect(screen.getByTestId('json-fields-section')).toBeTruthy();
    const button = screen.getByRole('button', { name: '按字段 user.name 过滤' });
    fireEvent.click(button);
    expect(onSelectField).toHaveBeenCalledWith('user.name');
  });

  it('点击高亮按钮回调字段路径且不触发过滤回调', () => {
    const onSelectField = vi.fn();
    const onHighlightField = vi.fn();
    render(
      <InspectorJsonFields
        fieldPaths={['user.name']}
        onSelectField={onSelectField}
        onHighlightField={onHighlightField}
      />,
    );

    const highlight = screen.getByRole('button', { name: '按字段 user.name 高亮' });
    expect(highlight.getAttribute('title')).toContain('user.name');
    fireEvent.click(highlight);

    expect(onHighlightField).toHaveBeenCalledWith('user.name');
    expect(onSelectField).not.toHaveBeenCalled();
  });

  it('空字段列表不渲染区块', () => {
    const { container } = render(<InspectorJsonFields fieldPaths={[]} onSelectField={vi.fn()} />);
    expect(container.firstChild).toBeNull();
    expect(screen.queryByTestId('json-fields-section')).toBeNull();
  });

  it('未提供高亮回调时不渲染高亮按钮', () => {
    render(<InspectorJsonFields fieldPaths={['user.name']} onSelectField={vi.fn()} />);
    expect(screen.getByRole('button', { name: '按字段 user.name 过滤' })).toBeTruthy();
    expect(screen.queryByRole('button', { name: '按字段 user.name 高亮' })).toBeNull();
  });

  it('展开候选值并点击值回调 equals 过滤，不触发字段过滤回调', () => {
    const onSelectField = vi.fn();
    const onSelectFieldValue = vi.fn();
    render(
      <InspectorJsonFields
        fieldPaths={['level']}
        fieldValues={{ level: ['ERROR', 'INFO'] }}
        onSelectField={onSelectField}
        onSelectFieldValue={onSelectFieldValue}
      />,
    );

    const toggle = screen.getByRole('button', { name: '显示字段 level 的候选值' });
    expect(toggle.getAttribute('aria-expanded')).toBe('false');
    expect(screen.queryByRole('button', { name: '按字段 level 等于 ERROR 过滤' })).toBeNull();

    fireEvent.click(toggle);
    expect(toggle.getAttribute('aria-expanded')).toBe('true');
    const errorValue = screen.getByRole('button', { name: '按字段 level 等于 ERROR 过滤' });
    expect(errorValue.getAttribute('title')).toContain('level = ERROR');
    fireEvent.click(errorValue);

    expect(onSelectFieldValue).toHaveBeenCalledWith('level', 'ERROR');
    expect(onSelectField).not.toHaveBeenCalled();

    fireEvent.click(toggle);
    expect(toggle.getAttribute('aria-expanded')).toBe('false');
    expect(screen.queryByRole('button', { name: '按字段 level 等于 ERROR 过滤' })).toBeNull();
  });

  it('无候选值或未提供值回调时不显示展开按钮', () => {
    const { rerender } = render(
      <InspectorJsonFields
        fieldPaths={['level', 'user.name']}
        fieldValues={{ level: [] }}
        onSelectField={vi.fn()}
        onSelectFieldValue={vi.fn()}
      />,
    );
    expect(screen.queryByRole('button', { name: /显示字段 .* 的候选值/ })).toBeNull();

    rerender(
      <InspectorJsonFields
        fieldPaths={['level']}
        fieldValues={{ level: ['ERROR'] }}
        onSelectField={vi.fn()}
      />,
    );
    expect(screen.queryByRole('button', { name: '显示字段 level 的候选值' })).toBeNull();
  });
});
