import { act, fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { RemotePathPicker } from './RemotePathPicker';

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
});
