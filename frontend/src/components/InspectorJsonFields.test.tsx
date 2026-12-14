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

  it('空字段列表不渲染区块', () => {
    const { container } = render(<InspectorJsonFields fieldPaths={[]} onSelectField={vi.fn()} />);
    expect(container.firstChild).toBeNull();
    expect(screen.queryByTestId('json-fields-section')).toBeNull();
  });
});
