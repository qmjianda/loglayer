import { describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import { AppRoot } from './AppRoot';

vi.mock('./App', () => ({
  default: () => {
    throw new Error('root boom');
  },
}));

describe('AppRoot 根级错误边界', () => {
  it('App 渲染抛错时显示根错误界面，而不是空白页面', () => {
    const consoleError = vi.spyOn(console, 'error').mockImplementation(() => {});
    try {
      render(<AppRoot />);
      expect(screen.getByText('渲染错误')).toBeTruthy();
      expect(screen.getByText('root boom')).toBeTruthy();
      expect(screen.getByText('页面组件渲染出错')).toBeTruthy();
      expect(screen.getByRole('button', { name: '重试' })).toBeTruthy();
    } finally {
      consoleError.mockRestore();
    }
  });
});
