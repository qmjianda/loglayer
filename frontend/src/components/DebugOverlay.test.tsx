import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { DiagnosticsReport, FileSnapshot, WorkspaceSnapshot } from '../generated/rpc';
import { DebugOverlay } from './DebugOverlay';
import { useSearchStore } from '../store/searchStore';
import { useWorkspaceProjection } from '../store/workspaceProjection';

vi.mock('../bridge_client', () => ({
  getDiagnostics: vi.fn(),
}));

import { getDiagnostics } from '../bridge_client';

const mockGetDiagnostics = vi.mocked(getDiagnostics);

function report(overrides: Partial<DiagnosticsReport> = {}): DiagnosticsReport {
  return {
    workspaceRevision: 5,
    eventSequence: 7,
    cacheStats: {
      pipeline: { memoryHit: 3, computed: 1 },
      search: { memoryHit: 2, computed: 2 },
      level_stats: { memoryHit: 4, computed: 1 },
    },
    cacheEntries: 12,
    cacheUsedBytes: 2048,
    cacheCapacityBytes: 4 * 1024 * 1024,
    cacheEvictions: 3,
    sessions: [
      {
        fileId: 'f1',
        sourceId: 'src-f1',
        sourceVersion: {
          sourceId: 'src-f1',
          generation: 1,
          size: 100,
          fingerprint: 'fp',
          encoding: 'utf-8',
          cutoffBytes: null,
        },
        sessionId: 'session-f1',
        revision: 1,
        sequence: 1,
        visibleLen: 10,
        matchCount: 2,
        displayLayout: {
          displayLen: 10,
          hiddenRunCount: 0,
          expandedRunCount: 0,
          layoutRevision: 0,
        },
        encoding: 'utf-8',
        size: 100,
        watchState: 'ready',
      },
    ],
    stageTimings: [{ stage: 'search', durationMs: 12, fileId: 'f1' }],
    ...overrides,
  };
}

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason?: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

function diagnosticsResult(value: DiagnosticsReport) {
  return { kind: 'diagnostics' as const, report: value };
}

function fileSnapshot(fileId: string): FileSnapshot {
  return {
    fileId,
    sourceId: `src-${fileId}`,
    sourceVersion: {
      sourceId: `src-${fileId}`,
      generation: 1,
      size: 100,
      fingerprint: 'fp',
      encoding: 'utf-8',
      cutoffBytes: null,
    },
    name: `${fileId}.log`,
    size: 100,
    lineCount: 10,
    visibleLen: 10,
    matchCount: 0,
    encoding: 'utf-8',
    encodingLabel: 'UTF-8',
    encodingSource: 'auto',
    jsonLines: false,
    jsonFieldPaths: [],
    jsonFieldValues: {},
    layers: [],
    search: null,
    revision: 0,
    bookmarks: [],
    displayLayout: {
      displayLen: 10,
      hiddenRunCount: 0,
      expandedRunCount: 0,
      layoutRevision: 0,
    },
    watch: null,
  };
}

function emptySnapshot(revision: number, sequence: number): WorkspaceSnapshot {
  return {
    workspaceRevision: revision,
    eventSequence: sequence,
    principal: { kind: 'local', id: null, displayName: 'local' },
    workspace: null,
    openFiles: [],
    pendingCliFiles: 0,
  };
}

beforeEach(() => {
  mockGetDiagnostics.mockReset();
  useSearchStore.setState({ tabs: {}, activePanelId: null });
  useWorkspaceProjection.getState().reset();
});

afterEach(() => {
  cleanup();
});

describe('DebugOverlay 诊断覆盖与响应栅栏', () => {
  it('缓存命中统计展示全部来源与缓存容量摘要', async () => {
    mockGetDiagnostics.mockResolvedValue(diagnosticsResult(report()));
    render(<DebugOverlay visible onClose={vi.fn()} />);

    await waitFor(() => {
      expect(screen.getByText('level_stats')).toBeTruthy();
    });
    const levelRow = screen.getByText('level_stats').closest('tr');
    expect(levelRow?.textContent).toContain('4');
    expect(levelRow?.textContent).toContain('1');
    expect(levelRow?.textContent).toContain('80%');
    expect(screen.getByText(/缓存条目 12/)).toBeTruthy();
    expect(screen.getByText(/已用 2\.0 KiB/)).toBeTruthy();
    expect(screen.getByText(/容量 4\.0 MiB/)).toBeTruthy();
    expect(screen.getByText(/淘汰 3/)).toBeTruthy();
  });

  it('展示每个面板的搜索状态而不是只显示当前面板', async () => {
    mockGetDiagnostics.mockReturnValue(deferred<ReturnType<typeof diagnosticsResult>>().promise);
    const store = useSearchStore.getState();
    store.ensureTab('panel-a');
    store.ensureTab('panel-b');
    store.setActivePanel('panel-a');
    store.setQuery('panel-a', 'alpha');
    store.setQuery('panel-b', 'beta');
    store.setCurrentMatch('panel-a', 2, 10);
    store.setCurrentMatch('panel-b', 0, 3);
    store.setIsSearching('panel-b', true);

    render(<DebugOverlay visible onClose={vi.fn()} />);

    expect(screen.getByText('panel-a')).toBeTruthy();
    expect(screen.getByText('panel-b')).toBeTruthy();
    expect(screen.getByText(/alpha/)).toBeTruthy();
    expect(screen.getByText(/beta/)).toBeTruthy();
    const panelB = screen.getByText('panel-b').closest('[data-panel-search-state]');
    expect(panelB?.textContent).toContain('rank: 0');
    expect(panelB?.textContent).toContain('searching: true');
  });

  it('事件流展示投影中的真实事件且过期事件不追加', async () => {
    mockGetDiagnostics.mockResolvedValue(diagnosticsResult(report()));
    const projection = useWorkspaceProjection.getState();
    projection.applySnapshot(emptySnapshot(1, 1));
    projection.applyEvent({
      sequence: 2,
      workspaceRevision: 2,
      event: { kind: 'fileLoaded', file: fileSnapshot('f1') },
    });
    projection.applyEvent({
      sequence: 3,
      workspaceRevision: 3,
      event: {
        kind: 'pipelineFinished',
        fileId: 'f1',
        visibleLen: 4,
        matchCount: 2,
        revision: 2,
        displayLayout: {
          displayLen: 4,
          hiddenRunCount: 0,
          expandedRunCount: 0,
          layoutRevision: 1,
        },
      },
    });
    // 重复/迟到事件不应进入事件流
    projection.applyEvent({
      sequence: 3,
      workspaceRevision: 3,
      event: { kind: 'fileClosed', fileId: 'f1' },
    });

    render(<DebugOverlay visible onClose={vi.fn()} />);

    expect(screen.getAllByText(/fileLoaded/)).toHaveLength(1);
    expect(screen.getByText(/pipelineFinished: f1 visible=4 matches=2/)).toBeTruthy();
    expect(screen.queryByText(/fileClosed/)).toBeNull();
  });

  it('过期诊断刷新响应不覆盖较新的报告', async () => {
    const first = deferred<ReturnType<typeof diagnosticsResult>>();
    const second = deferred<ReturnType<typeof diagnosticsResult>>();
    mockGetDiagnostics.mockReturnValueOnce(first.promise).mockReturnValueOnce(second.promise);
    render(<DebugOverlay visible onClose={vi.fn()} />);

    fireEvent.click(screen.getByRole('button', { name: /刷新/ }));
    await act(async () => {
      second.resolve(
        diagnosticsResult(
          report({
            sessions: [report().sessions[0], { ...report().sessions[0], fileId: 'newer' }],
          }),
        ),
      );
      await Promise.resolve();
    });
    await waitFor(() => {
      expect(screen.getByText('newer')).toBeTruthy();
    });

    await act(async () => {
      first.resolve(
        diagnosticsResult(
          report({
            sessions: [report().sessions[0], { ...report().sessions[0], fileId: 'older' }],
          }),
        ),
      );
      await Promise.resolve();
    });
    expect(screen.getByText('newer')).toBeTruthy();
    expect(screen.queryByText('older')).toBeNull();
  });

  it('诊断请求失败展示错误态并在刷新成功后恢复', async () => {
    mockGetDiagnostics.mockRejectedValueOnce(new Error('offline')).mockResolvedValueOnce(
      diagnosticsResult(
        report({
          sessions: [report().sessions[0], { ...report().sessions[0], fileId: 'recovered' }],
        }),
      ),
    );
    render(<DebugOverlay visible onClose={vi.fn()} />);

    await waitFor(() => {
      expect(screen.getByText(/诊断数据不可用/)).toBeTruthy();
    });
    fireEvent.click(screen.getByRole('button', { name: /刷新/ }));
    await waitFor(() => {
      expect(screen.getByText('recovered')).toBeTruthy();
    });
    expect(screen.queryByText(/诊断数据不可用/)).toBeNull();
  });

  it('关闭后在途诊断响应失效且重新打开不显示陈旧快照', async () => {
    const first = deferred<ReturnType<typeof diagnosticsResult>>();
    const second = deferred<ReturnType<typeof diagnosticsResult>>();
    mockGetDiagnostics.mockReturnValueOnce(first.promise).mockReturnValueOnce(second.promise);
    const { rerender } = render(<DebugOverlay visible onClose={vi.fn()} />);

    rerender(<DebugOverlay visible={false} onClose={vi.fn()} />);
    await act(async () => {
      first.resolve(
        diagnosticsResult(
          report({
            sessions: [report().sessions[0], { ...report().sessions[0], fileId: 'stale' }],
          }),
        ),
      );
      await Promise.resolve();
    });

    rerender(<DebugOverlay visible onClose={vi.fn()} />);
    expect(screen.queryByText('stale')).toBeNull();
    await waitFor(() => {
      expect(mockGetDiagnostics).toHaveBeenCalledTimes(2);
    });

    await act(async () => {
      second.resolve(
        diagnosticsResult(
          report({
            sessions: [report().sessions[0], { ...report().sessions[0], fileId: 'fresh' }],
          }),
        ),
      );
      await Promise.resolve();
    });
    await waitFor(() => {
      expect(screen.getByText('fresh')).toBeTruthy();
    });
  });
});
