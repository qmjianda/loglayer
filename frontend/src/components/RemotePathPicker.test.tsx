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
});
