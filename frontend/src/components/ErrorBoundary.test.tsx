import { describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import { ErrorBoundary } from './ErrorBoundary';

const Boom = (): never => {
  throw new Error('boom');
};

describe('ErrorBoundary 渲染错误隔离', () => {
  it('捕获子组件异常并显示错误信息与重试按钮', () => {
    const consoleError = vi.spyOn(console, 'error').mockImplementation(() => {});
    try {
      render(
        <ErrorBoundary>
          <Boom />
        </ErrorBoundary>,
      );
      expect(screen.getByText('渲染错误')).toBeTruthy();
      expect(screen.getByText('boom')).toBeTruthy();
      expect(screen.getByRole('button', { name: '重试' })).toBeTruthy();
    } finally {
      consoleError.mockRestore();
    }
  });
});
