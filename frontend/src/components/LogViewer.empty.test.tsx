import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, render, screen } from '@testing-library/react';
import { LogViewer } from './LogViewer';

vi.mock('../bridge_client', () => ({
  readDisplayRows: vi.fn(async () => null),
}));

afterEach(cleanup);

describe('LogViewer 空视图', () => {
  it('0 行文件显示空状态而不是 Loading', () => {
    render(
      <LogViewer
        totalLines={0}
        fileId="empty"
        searchQuery=""
        searchConfig={{ regex: false, caseSensitive: false, wholeWord: false }}
        onAddLayer={vi.fn()}
      />,
    );
    expect(screen.getByText('没有可见的日志行')).toBeTruthy();
    expect(screen.queryByText(/Loading lines/)).toBeNull();
  });
  it('非空文件尚未测量完成时显示中文加载文案', () => {
    render(
      <LogViewer
        totalLines={10}
        fileId="f1"
        searchQuery=""
        searchConfig={{ regex: false, caseSensitive: false, wholeWord: false }}
        onAddLayer={vi.fn()}
      />,
    );
    expect(screen.getByText('正在加载日志行...')).toBeTruthy();
    expect(screen.queryByText(/Loading lines/)).toBeNull();
  });
  it('非激活面板不显示监视浮层', () => {
    render(
      <LogViewer
        totalLines={1}
        fileId="f1"
        searchQuery=""
        searchConfig={{ regex: false, caseSensitive: false, wholeWord: false }}
        watching
        isActive={false}
        watchStatus={{ state: 'ready', sessionId: 's', revision: 1, sequence: 1 } as any}
        onAddLayer={vi.fn()}
      />,
    );
    expect(screen.queryByRole('button', { name: /自动跟随/ })).toBeNull();
  });

  it('激活面板显示监视浮层', () => {
    render(
      <LogViewer
        totalLines={1}
        fileId="f1"
        searchQuery=""
        searchConfig={{ regex: false, caseSensitive: false, wholeWord: false }}
        watching
        isActive
        watchStatus={{ state: 'ready', sessionId: 's', revision: 1, sequence: 1 } as any}
        onAddLayer={vi.fn()}
      />,
    );
    expect(screen.getByRole('button', { name: /自动跟随/ })).toBeTruthy();
  });
});
