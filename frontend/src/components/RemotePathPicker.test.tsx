import { act, fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { RemotePathPicker, buildRemoteBreadcrumbs, getRemoteParentPath } from './RemotePathPicker';
import { STORAGE_KEYS } from '../utils/storage';

vi.mock('../hooks/usePlatformInfo', () => ({
  usePlatformInfo: () => ({ isWindows: false, loading: false }),
}));

class ResizeObserverStub {
  observe() {}
  unobserve() {}
  disconnect() {}
}

vi.stubGlobal('ResizeObserver', ResizeObserverStub);

type Deferred<T> = {
  promise: Promise<T>;
  resolve: (value: T) => void;
};

const defer = <T,>(): Deferred<T> => {
  let resolvePromise: (value: T) => void = () => undefined;
  const promise = new Promise<T>((resolve) => {
    resolvePromise = resolve;
  });
  return { promise, resolve: resolvePromise };
};

describe('RemotePathPicker', () => {
  it('较早的目录请求晚返回时不覆盖最新目录', async () => {
    const rootRequest = defer<{ name: string; path: string; isDir: boolean; size: number }[]>();
    const tmpRequest = defer<{ name: string; path: string; isDir: boolean; size: number }[]>();
    const listDirectory = vi.fn((path: string) => {
      if (path === '/') return rootRequest.promise;
      if (path === '/tmp/') return tmpRequest.promise;
      return Promise.resolve([]);
    });

    render(
      <RemotePathPicker
        open
        onOpenChange={vi.fn()}
        onSelect={vi.fn()}
        listDirectory={listDirectory}
        mode="both"
      />,
    );

    const input = screen.getByPlaceholderText('输入路径或搜索...');
    fireEvent.change(input, { target: { value: '/tmp/' } });

    await act(async () => {
      tmpRequest.resolve([{ name: 'target.log', path: '/tmp/target.log', isDir: false, size: 10 }]);
    });

    expect(await screen.findByText('target.log')).toBeTruthy();

    await act(async () => {
      rootRequest.resolve([{ name: 'root.txt', path: '/root.txt', isDir: false, size: 1 }]);
    });

    expect(screen.queryByText('root.txt')).toBeNull();
    expect(screen.getByText('target.log')).toBeTruthy();
  });

  it('关闭后迟到的目录响应不覆盖上次路径记忆', async () => {
    localStorage.setItem(STORAGE_KEYS.remotePickerLastPath, '/saved');
    const pending = defer<{ name: string; path: string; isDir: boolean; size: number }[]>();
    const listDirectory = vi.fn(() => pending.promise);
    const { rerender } = render(
      <RemotePathPicker
        open
        initialPath="/tmp/"
        onOpenChange={vi.fn()}
        onSelect={vi.fn()}
        listDirectory={listDirectory}
        mode="both"
      />,
    );

    rerender(
      <RemotePathPicker
        open={false}
        initialPath="/tmp/"
        onOpenChange={vi.fn()}
        onSelect={vi.fn()}
        listDirectory={listDirectory}
        mode="both"
      />,
    );

    await act(async () => {
      pending.resolve([{ name: 'late.log', path: '/tmp/late.log', isDir: false, size: 1 }]);
    });

    expect(localStorage.getItem(STORAGE_KEYS.remotePickerLastPath)).toBe('/saved');
  });

  it('卸载后迟到的目录响应不写入上次路径记忆', async () => {
    localStorage.setItem(STORAGE_KEYS.remotePickerLastPath, '/saved');
    const pending = defer<{ name: string; path: string; isDir: boolean; size: number }[]>();
    const listDirectory = vi.fn(() => pending.promise);
    const { unmount } = render(
      <RemotePathPicker
        open
        initialPath="/var/"
        onOpenChange={vi.fn()}
        onSelect={vi.fn()}
        listDirectory={listDirectory}
        mode="both"
      />,
    );
    unmount();
    await act(async () => {
      pending.resolve([{ name: 'late.log', path: '/var/late.log', isDir: false, size: 1 }]);
    });
    expect(localStorage.getItem(STORAGE_KEYS.remotePickerLastPath)).toBe('/saved');
  });

  it('Unix 家目录路径保持 ~ 前缀面包屑且不显示错误父级', async () => {
    const listDirectory = vi.fn().mockResolvedValue([]);
    render(
      <RemotePathPicker
        open
        onOpenChange={vi.fn()}
        onSelect={vi.fn()}
        listDirectory={listDirectory}
        initialPath="~"
        mode="folder"
      />,
    );
    await act(async () => {
      await Promise.resolve();
    });
    expect(screen.queryByText('..')).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: '~' }));
    await act(async () => {
      await Promise.resolve();
    });
    expect(listDirectory).toHaveBeenCalledWith('~');
    expect(listDirectory).not.toHaveBeenCalledWith('/~');
  });

  it('Windows 盘符路径父目录与面包屑不产生双反斜杠', () => {
    expect(getRemoteParentPath('C:\\', true)).toBe('C:\\');
    expect(getRemoteParentPath('C:\\Users', true)).toBe('C:\\');
    expect(getRemoteParentPath('C:\\Users\\me', true)).toBe('C:\\Users');
    expect(buildRemoteBreadcrumbs('C:\\Users\\me', true)).toEqual([
      { name: 'C:', path: 'C:\\' },
      { name: 'Users', path: 'C:\\Users' },
      { name: 'me', path: 'C:\\Users\\me' },
    ]);
  });

  it('Unix ~ 路径面包屑与父目录保持 ~ 前缀', () => {
    expect(getRemoteParentPath('~', false)).toBe('~');
    expect(getRemoteParentPath('~/logs/', false)).toBe('~');
    expect(getRemoteParentPath('/tmp/a', false)).toBe('/tmp');
    expect(getRemoteParentPath('/', false)).toBe('/');
    expect(buildRemoteBreadcrumbs('~/logs/app.log', false)).toEqual([
      { name: '~', path: '~' },
      { name: 'logs', path: '~/logs' },
      { name: 'app.log', path: '~/logs/app.log' },
    ]);
    expect(buildRemoteBreadcrumbs('/', false)).toEqual([]);
  });

  it('按 Esc 关闭路径选择器且阻止事件冒泡到全局快捷键', async () => {
    const onOpenChange = vi.fn();
    const globalKeydown = vi.fn();
    window.addEventListener('keydown', globalKeydown);
    try {
      render(
        <RemotePathPicker
          open
          onOpenChange={onOpenChange}
          onSelect={vi.fn()}
          listDirectory={vi.fn().mockResolvedValue([])}
          mode="both"
        />,
      );
      const input = screen.getByPlaceholderText('输入路径或搜索...');
      fireEvent.keyDown(input, { key: 'Escape' });
      expect(onOpenChange).toHaveBeenCalledWith(false);
      expect(globalKeydown).not.toHaveBeenCalled();
    } finally {
      window.removeEventListener('keydown', globalKeydown);
    }
  });

  it('选择器容器具备模态对话框语义与标题', () => {
    render(
      <RemotePathPicker
        open
        title="选择路径"
        onOpenChange={vi.fn()}
        onSelect={vi.fn()}
        listDirectory={vi.fn().mockResolvedValue([])}
        mode="both"
      />,
    );
    expect(screen.getByRole('dialog', { name: '选择路径' })).toBeTruthy();
  });

  it('关闭选择器后焦点返回打开前的触发元素', () => {
    const trigger = document.createElement('button');
    trigger.textContent = '浏览并打开';
    document.body.appendChild(trigger);
    trigger.focus();
    try {
      const listDirectory = vi.fn().mockResolvedValue([]);
      const { rerender, unmount } = render(
        <RemotePathPicker
          open
          onOpenChange={vi.fn()}
          onSelect={vi.fn()}
          listDirectory={listDirectory}
          mode="both"
        />,
      );
      rerender(
        <RemotePathPicker
          open={false}
          onOpenChange={vi.fn()}
          onSelect={vi.fn()}
          listDirectory={listDirectory}
          mode="both"
        />,
      );
      expect(document.activeElement).toBe(trigger);
      // 再次打开后卸载也应恢复焦点
      rerender(
        <RemotePathPicker
          open
          onOpenChange={vi.fn()}
          onSelect={vi.fn()}
          listDirectory={listDirectory}
          mode="both"
        />,
      );
      unmount();
      expect(document.activeElement).toBe(trigger);
    } finally {
      trigger.remove();
    }
  });

  it('错误态与关闭按钮使用 SVG 图标而非 emoji/字符', async () => {
    const { container } = render(
      <RemotePathPicker
        open
        onOpenChange={vi.fn()}
        onSelect={vi.fn()}
        listDirectory={vi.fn().mockRejectedValue(new Error('目录加载失败'))}
        mode="both"
      />,
    );
    expect(await screen.findByText('目录加载失败')).toBeTruthy();
    expect(container.textContent).not.toContain('⚠️');
    const closeButton = screen.getByRole('button', { name: '关闭' });
    expect(closeButton.querySelector('svg')).toBeTruthy();
    expect(closeButton.textContent?.trim()).toBe('');
  });

  it('成功选择文件后不把焦点强制拉回触发元素', async () => {
    const trigger = document.createElement('button');
    trigger.textContent = '浏览并打开';
    document.body.appendChild(trigger);
    trigger.focus();
    try {
      const onSelect = vi.fn();
      const listDirectory = vi
        .fn()
        .mockResolvedValue([{ name: 'pick.log', path: '/tmp/pick.log', isDir: false, size: 10 }]);
      const { rerender } = render(
        <RemotePathPicker
          open
          initialPath="/tmp/"
          onOpenChange={vi.fn()}
          onSelect={onSelect}
          listDirectory={listDirectory}
          mode="both"
        />,
      );
      fireEvent.click(await screen.findByText('pick.log'));
      expect(onSelect).toHaveBeenCalledWith('/tmp/pick.log', false);

      rerender(
        <RemotePathPicker
          open={false}
          onOpenChange={vi.fn()}
          onSelect={onSelect}
          listDirectory={listDirectory}
          mode="both"
        />,
      );
      expect(document.activeElement).not.toBe(trigger);
    } finally {
      trigger.remove();
    }
  });
});
