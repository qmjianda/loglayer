import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { WorkspaceSearchPanel } from './WorkspaceSearchPanel';
import { searchWorkspace } from '../bridge_client';
import { useWorkspaceSearchStore } from '../store/workspaceSearchStore';

vi.mock('../bridge_client', () => ({
  searchWorkspace: vi.fn(),
}));

beforeEach(() => {
  useWorkspaceSearchStore.getState().reset();
});

afterEach(cleanup);

const root = { path: '/tmp/ws', name: 'ws' };

describe('WorkspaceSearchPanel', () => {
  it('无工作区显示提示', () => {
    render(<WorkspaceSearchPanel workspaceRoot={null} onOpenResult={vi.fn()} />);
    expect(screen.getByText('尚未打开工作区')).toBeTruthy();
  });

  it('搜索并点击结果跳转', async () => {
    vi.mocked(searchWorkspace).mockResolvedValue({
      files: [
        {
          path: '/tmp/ws/a.log',
          name: 'a.log',
          matches: [{ line: 3, content: 'ERROR timeout' }],
        },
      ],
      total: 1,
      truncated: false,
    });
    const onOpenResult = vi.fn();
    render(<WorkspaceSearchPanel workspaceRoot={root} onOpenResult={onOpenResult} />);

    fireEvent.change(screen.getByLabelText('搜索工作区日志'), { target: { value: 'ERROR' } });
    fireEvent.keyDown(screen.getByLabelText('搜索工作区日志'), { key: 'Enter' });

    await waitFor(() =>
      expect(searchWorkspace).toHaveBeenCalledWith('/tmp/ws', 'ERROR', expect.any(Object)),
    );
    fireEvent.click(await screen.findByTestId('workspace-result'));
    expect(onOpenResult).toHaveBeenCalledWith('/tmp/ws/a.log', 3, 'ERROR', expect.any(Object));
  });

  it('卸载重挂后保留查询与结果', async () => {
    vi.mocked(searchWorkspace).mockResolvedValue({
      files: [
        {
          path: '/tmp/ws/a.log',
          name: 'a.log',
          matches: [{ line: 3, content: 'ERROR timeout' }],
        },
      ],
      total: 1,
      truncated: false,
    });
    const first = render(<WorkspaceSearchPanel workspaceRoot={root} onOpenResult={vi.fn()} />);
    const input = screen.getByLabelText('搜索工作区日志');
    fireEvent.change(input, { target: { value: 'ERROR' } });
    fireEvent.keyDown(input, { key: 'Enter' });
    expect(await screen.findByTestId('workspace-result')).toBeTruthy();
    first.unmount();

    render(<WorkspaceSearchPanel workspaceRoot={root} onOpenResult={vi.fn()} />);
    expect((screen.getByLabelText('搜索工作区日志') as HTMLInputElement).value).toBe('ERROR');
    expect(screen.getByTestId('workspace-result')).toBeTruthy();
  });

  it('显示截断提示', async () => {
    vi.mocked(searchWorkspace).mockResolvedValue({
      files: [
        {
          path: '/tmp/ws/a.log',
          name: 'a.log',
          matches: [{ line: 1, content: 'hit' }],
        },
      ],
      total: 1,
      truncated: true,
    });
    render(<WorkspaceSearchPanel workspaceRoot={root} onOpenResult={vi.fn()} />);
    const input = screen.getByLabelText('搜索工作区日志');
    fireEvent.change(input, { target: { value: 'hit' } });
    fireEvent.keyDown(input, { key: 'Enter' });
    expect(await screen.findByText(/仅显示前 1 条/)).toBeTruthy();
  });

  it('显示错误与重试', async () => {
    vi.mocked(searchWorkspace).mockResolvedValue({
      files: [],
      total: 0,
      truncated: true,
      error: '搜索失败',
    });
    render(<WorkspaceSearchPanel workspaceRoot={root} onOpenResult={vi.fn()} />);
    const input = screen.getByLabelText('搜索工作区日志');
    fireEvent.change(input, { target: { value: 'x' } });
    fireEvent.keyDown(input, { key: 'Enter' });
    expect(await screen.findByText('搜索失败')).toBeTruthy();
    expect(screen.getByText('重试')).toBeTruthy();
  });
  it('加载中重复 Enter 不发起并发请求', async () => {
    vi.mocked(searchWorkspace).mockClear();
    vi.mocked(searchWorkspace).mockReturnValue(new Promise(() => {}));
    render(<WorkspaceSearchPanel workspaceRoot={root} onOpenResult={vi.fn()} />);
    const input = screen.getByLabelText('搜索工作区日志');
    fireEvent.change(input, { target: { value: 'ERROR' } });
    fireEvent.keyDown(input, { key: 'Enter' });
    fireEvent.keyDown(input, { key: 'Enter' });
    await waitFor(() => expect(searchWorkspace).toHaveBeenCalledTimes(1));
  });
});
