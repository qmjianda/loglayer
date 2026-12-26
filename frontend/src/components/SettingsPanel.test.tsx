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
  it('自动换行在可变行高前禁用', () => {
    renderPanel();
    fireEvent.click(screen.getByRole('button', { name: '查看器' }));
    const checkbox = screen.getByRole('checkbox', { name: /自动换行/ }) as HTMLInputElement;
    expect(checkbox.disabled).toBe(true);
    expect(screen.getByText('虚拟滚动暂不支持可变行高，当前不可用')).toBeTruthy();
  });

  it('高级设置提供并发线程数控件并映射到引擎预算', () => {
    renderPanel();
    fireEvent.click(screen.getByRole('button', { name: '高级' }));
    expect(screen.getByText('并发线程数')).toBeTruthy();
    expect(screen.getByDisplayValue('4')).toBeTruthy();
  });
});
