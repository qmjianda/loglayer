/**
 * LogViewer 横向滚动渲染开销回归测试。
 *
 * 问题：scrollLeft 是只写不读的 state，横向滚动时每帧触发整个 LogViewer 重渲染；
 * 而 scrollTop 未变化时本不需要任何渲染。
 * 期望：仅横向滚动（scrollTop 不变）不触发组件 re-render。
 */
import { afterEach, describe, expect, it, vi } from 'vitest';
import { Profiler } from 'react';
import { cleanup, render, waitFor } from '@testing-library/react';
import { LogViewer } from './LogViewer';

vi.mock('../bridge_client', () => ({
  readDisplayRows: vi.fn(async () => null),
}));

afterEach(cleanup);

describe('LogViewer 横向滚动渲染开销', () => {
  it('仅横向滚动（scrollTop 不变）不触发组件重渲染', async () => {
    let renders = 0;
    render(
      <Profiler id="logviewer" onRender={() => (renders += 1)}>
        <LogViewer
          totalLines={0}
          fileId="empty"
          searchQuery=""
          searchConfig={{ regex: false, caseSensitive: false, wholeWord: false }}
          onAddLayer={vi.fn()}
        />
      </Profiler>,
    );

    const viewer = document.querySelector('[data-logviewer]') as HTMLElement;
    expect(viewer).toBeTruthy();

    // 等待挂载期测量/effect 稳定
    await waitFor(() => expect(renders).toBeGreaterThan(0));
    await new Promise((resolve) => setTimeout(resolve, 50));
    const before = renders;

    // 仅横向滚动；scrollTop 保持 0
    Object.defineProperty(viewer, 'scrollLeft', { value: 120, configurable: true });
    viewer.dispatchEvent(new Event('scroll'));
    await new Promise((resolve) => setTimeout(resolve, 100));

    expect(renders).toBe(before);
  });
});
