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

  it('结果支持方向键导航且当前项可聚焦', async () => {
    vi.mocked(searchWorkspace).mockResolvedValue({
      files: [
        {
          path: '/tmp/ws/a.log',
          name: 'a.log',
          matches: [
            { line: 1, content: 'ERROR a1' },
            { line: 2, content: 'ERROR a2' },
          ],
        },
        {
          path: '/tmp/ws/b.log',
          name: 'b.log',
          matches: [
            { line: 3, content: 'ERROR b1' },
            { line: 4, content: 'ERROR b2' },
          ],
        },
      ],
      total: 4,
      truncated: false,
    });
    render(<WorkspaceSearchPanel workspaceRoot={root} onOpenResult={vi.fn()} />);
    const input = screen.getByLabelText('搜索工作区日志');
    fireEvent.change(input, { target: { value: 'ERROR' } });
    fireEvent.keyDown(input, { key: 'Enter' });

    const buttons = await screen.findAllByTestId('workspace-result');
    expect(buttons).toHaveLength(4);
    // 只允许一个 Tab 停靠点，避免 Tab 遍历 1000 条结果
    expect(buttons[0].tabIndex).toBe(0);
    expect(buttons[1].tabIndex).toBe(-1);

    // 输入框 ArrowDown 进入结果列表
    fireEvent.keyDown(input, { key: 'ArrowDown' });
    await waitFor(() => expect(document.activeElement).toBe(buttons[0]));

    fireEvent.keyDown(buttons[0], { key: 'ArrowDown' });
    expect(document.activeElement).toBe(buttons[1]);
    fireEvent.keyDown(buttons[1], { key: 'ArrowUp' });
    expect(document.activeElement).toBe(buttons[0]);
    fireEvent.keyDown(buttons[0], { key: 'End' });
    expect(document.activeElement).toBe(buttons[3]);
    fireEvent.keyDown(buttons[3], { key: 'Home' });
    expect(document.activeElement).toBe(buttons[0]);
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

  it('零结果但结果不完整时显示截断提示而非静默空态', async () => {
    vi.mocked(searchWorkspace).mockResolvedValue({
      files: [],
      total: 0,
      truncated: true,
    });
    render(<WorkspaceSearchPanel workspaceRoot={root} onOpenResult={vi.fn()} />);
    const input = screen.getByLabelText('搜索工作区日志');
    fireEvent.change(input, { target: { value: 'needle' } });
    fireEvent.keyDown(input, { key: 'Enter' });
    expect(await screen.findByText('没有找到匹配')).toBeTruthy();
    expect(screen.getByText(/部分文件未搜索/)).toBeTruthy();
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
