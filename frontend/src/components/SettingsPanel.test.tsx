import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { SettingsPanel } from './SettingsPanel';
import { SettingsProvider } from '../hooks/useSettings';
import { ToastContainer } from './common/Toast';

afterEach(() => {
  cleanup();
  localStorage.clear();
});

const renderPanel = (onOpenShortcuts = vi.fn()) =>
  render(
    <SettingsProvider>
      <SettingsPanel isOpen onClose={() => undefined} onOpenShortcuts={onOpenShortcuts} />
      <ToastContainer />
    </SettingsProvider>,
  );

describe('SettingsPanel', () => {
  it('只展示已接线的设置项', () => {
    renderPanel();

    expect(screen.getByText('外观')).toBeTruthy();
    expect(screen.getByText('主题')).toBeTruthy();
    expect(screen.queryByText('文件编码')).toBeNull();
    expect(screen.queryByText('记住窗口位置和大小')).toBeNull();
    expect(screen.queryByText('后端服务器地址')).toBeNull();
    expect(screen.queryByText('打开文件时同步图层')).toBeNull();
  });

  it('提供快捷键面板入口', () => {
    const onOpenShortcuts = vi.fn();
    renderPanel(onOpenShortcuts);

    fireEvent.click(screen.getByRole('button', { name: '键盘快捷键' }));
    expect(onOpenShortcuts).toHaveBeenCalled();
  });

  it('保存时显示成功提示', async () => {
    renderPanel();

    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    expect(await screen.findByText('设置已保存')).toBeTruthy();
  });
});
