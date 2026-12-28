import { StrictMode, type ReactNode } from 'react';
import { act, renderHook } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { FileLoadedInfo } from './useBridge';
import { openFile } from '../bridge_client';
import {
  clearBridgedCount,
  getBridgedCount,
  mergeFileLoaded,
  findExistingFileByPath,
  setBridgedCount,
  useFileManagement,
  type FileData,
} from './useFileManagement';
import { invalidateBookmarkCache } from './useBookmarks';

vi.mock('./useBookmarks', () => ({
  invalidateBookmarkCache: vi.fn(),
}));

vi.mock('../bridge_client', () => ({
  openFile: vi.fn().mockResolvedValue(true),
  openFileDetailed: undefined,
  closeFile: vi.fn().mockResolvedValue(undefined),
  selectFiles: vi.fn().mockResolvedValue([]),
  selectFolder: vi.fn().mockResolvedValue(''),
  listLogsInFolder: vi.fn().mockResolvedValue([]),
}));

const makeFile = (overrides: Partial<FileData> = {}): FileData => ({
  id: 'f1',
  name: 'a.log',
  size: 10,
  lineCount: 0,
  rawCount: 0,
  layers: [],
  isBridged: true,
  path: '/tmp/a.log',
  wasOpen: true,
  history: { past: [], future: [] },
  ...overrides,
});

const info: FileLoadedInfo = {
  name: 'a.log',
  size: 100,
  lineCount: 10,
  path: '/tmp/a.log',
};

const strictWrapper = ({ children }: { children: ReactNode }) => (
  <StrictMode>{children}</StrictMode>
);

beforeEach(() => {
  for (const id of ['f1', 'f-closed', 'cli-1', 'missing']) {
    clearBridgedCount(id);
  }
  vi.mocked(openFile).mockReset().mockResolvedValue(true);
});

describe('mergeFileLoaded', () => {
  it('更新已有打开文件且不修改原数组', () => {
    const prev = [makeFile()];

    const next = mergeFileLoaded(prev, 'f1', {
      ...info,
      lineCount: 42,
      size: 2048,
      path: '/new/a.log',
    });

    expect(next).not.toBe(prev);
    expect(prev[0].lineCount).toBe(0);
    expect(next).toHaveLength(1);
    expect(next[0]).toMatchObject({
      id: 'f1',
      lineCount: 42,
      rawCount: 42,
      size: 2048,
      path: '/new/a.log',
    });
  });

  it('更新或写入编码元数据', () => {
    const prev = [makeFile({ encoding: 'utf-8', encodingLabel: 'UTF-8' })];

    const next = mergeFileLoaded(prev, 'f1', {
      ...info,
      encoding: 'gbk',
      encodingLabel: 'GBK',
      encodingSource: 'user',
    });

    expect(next[0]).toMatchObject({
      encoding: 'gbk',
      encodingLabel: 'GBK',
      encodingSource: 'user',
    });

    const cli = mergeFileLoaded([], 'cli-1', {
      ...info,
      name: 'cli.log',
      path: undefined,
      encoding: 'utf-16-le',
      encodingLabel: 'UTF-16 LE',
      encodingSource: 'bom',
    });
    expect(cli[0]).toMatchObject({
      encoding: 'utf-16-le',
      encodingLabel: 'UTF-16 LE',
      encodingSource: 'bom',
    });
  });

  it('更新或写入 JSON Lines 元数据', () => {
    const prev = [makeFile({ jsonLines: false, jsonFieldPaths: [], jsonFieldValues: {} })];
    const next = mergeFileLoaded(prev, 'f1', {
      ...info,
      jsonLines: true,
      jsonFieldPaths: ['level', 'user.id'],
      jsonFieldValues: { level: ['ERROR', 'INFO'], 'user.id': ['1', '2'] },
    });
    expect(next[0]).toMatchObject({
      jsonLines: true,
      jsonFieldPaths: ['level', 'user.id'],
      jsonFieldValues: { level: ['ERROR', 'INFO'], 'user.id': ['1', '2'] },
    });

    const cleared = mergeFileLoaded(next, 'f1', {
      ...info,
      jsonLines: false,
      jsonFieldPaths: [],
      jsonFieldValues: {},
    });
    expect(cleared[0]).toMatchObject({
      jsonLines: false,
      jsonFieldPaths: [],
      jsonFieldValues: {},
    });

    const cli = mergeFileLoaded([], 'cli-1', {
      ...info,
      name: 'cli.log',
      path: undefined,
    });
    expect(cli[0]).toMatchObject({
      jsonLines: false,
      jsonFieldPaths: [],
      jsonFieldValues: {},
    });
  });

  it('FileLoaded 快照布局替换旧会话布局（重新打开新会话修订号可从 0 开始）', () => {
    const prev = [
      makeFile({
        displayCount: 5,
        hiddenRunCount: 2,
        expandedRunCount: 1,
        layoutRevision: 7,
      }),
    ];
    const reopened = mergeFileLoaded(prev, 'f1', {
      ...info,
      displayLayout: {
        displayLen: 10,
        hiddenRunCount: 0,
        expandedRunCount: 0,
        layoutRevision: 0,
        searchMatchCount: 0,
      },
    });
    expect(reopened[0]).toMatchObject({
      displayCount: 10,
      hiddenRunCount: 0,
      expandedRunCount: 0,
      layoutRevision: 0,
    });

    const fresh = mergeFileLoaded(prev, 'f1', {
      ...info,
      displayLayout: {
        displayLen: 6,
        hiddenRunCount: 2,
        expandedRunCount: 2,
        layoutRevision: 8,
        searchMatchCount: 3,
      },
    });
    expect(fresh[0]).toMatchObject({
      displayCount: 6,
      hiddenRunCount: 2,
      expandedRunCount: 2,
      layoutRevision: 8,
    });
  });

  it('关闭文件返回原数组', () => {
    const prev = [makeFile({ wasOpen: false })];

    expect(mergeFileLoaded(prev, 'f1', info)).toBe(prev);
  });

  it('未知非 CLI 文件返回原数组', () => {
    const prev: FileData[] = [];

    expect(mergeFileLoaded(prev, 'missing', info)).toBe(prev);
  });

  it('CLI 未知文件追加并保留已有文件', () => {
    const prev = [makeFile()];

    const next = mergeFileLoaded(prev, 'cli-1', {
      ...info,
      name: 'cli.log',
      path: undefined,
    });

    expect(next).toHaveLength(2);
    expect(next[0]).toBe(prev[0]);
    expect(next[1]).toMatchObject({
      id: 'cli-1',
      name: 'cli.log',
      lineCount: 10,
      isBridged: true,
      wasOpen: true,
    });
  });

  it('allowAppend 允许正在打开的非 CLI 未知文件追加', () => {
    const prev: FileData[] = [];

    expect(mergeFileLoaded(prev, 'new-id', info)).toBe(prev);

    const next = mergeFileLoaded(prev, 'new-id', info, true);
    expect(next).toHaveLength(1);
    expect(next[0]).toMatchObject({ id: 'new-id', lineCount: 10 });
  });
});

describe('useFileManagement.applyFileLoaded', () => {
  it('StrictMode 下 CLI 文件只加入一次，并写入 count、激活文件', () => {
    const { result } = renderHook(() => useFileManagement(), { wrapper: strictWrapper });

    let accepted = false;
    act(() => {
      accepted = result.current.applyFileLoaded('cli-1', {
        ...info,
        name: 'cli.log',
        path: undefined,
      });
    });

    expect(accepted).toBe(true);
    expect(result.current.files).toHaveLength(1);
    expect(result.current.files[0]).toMatchObject({ id: 'cli-1', name: 'cli.log', lineCount: 10 });
    expect(result.current.activeFileId).toBe('cli-1');
    expect(getBridgedCount('cli-1')).toBe(10);
  });

  it('关闭文件的迟到信号被忽略', () => {
    const { result } = renderHook(() => useFileManagement(), { wrapper: strictWrapper });

    act(() => {
      result.current.setFiles([makeFile({ id: 'f-closed', wasOpen: false })]);
    });

    let accepted = true;
    act(() => {
      accepted = result.current.applyFileLoaded('f-closed', info);
    });

    expect(accepted).toBe(false);
    expect(result.current.files).toHaveLength(1);
    expect(result.current.files[0].wasOpen).toBe(false);
    expect(result.current.activeFileId).toBeNull();
    expect(getBridgedCount('f-closed')).toBeUndefined();
  });

  it('未知非 CLI 文件被忽略', () => {
    const { result } = renderHook(() => useFileManagement(), { wrapper: strictWrapper });

    let accepted = true;
    act(() => {
      accepted = result.current.applyFileLoaded('missing', info);
    });

    expect(accepted).toBe(false);
    expect(result.current.files).toHaveLength(0);
    expect(getBridgedCount('missing')).toBeUndefined();
  });

  it('已有打开文件更新元数据，列表顺序不变', () => {
    const { result } = renderHook(() => useFileManagement(), { wrapper: strictWrapper });

    act(() => {
      result.current.setFiles([makeFile(), makeFile({ id: 'f2', name: 'b.log' })]);
    });

    let accepted = false;
    act(() => {
      accepted = result.current.applyFileLoaded('f1', { ...info, lineCount: 42 });
    });

    expect(accepted).toBe(true);
    expect(result.current.files.map((file) => file.id)).toEqual(['f1', 'f2']);
    expect(result.current.files[0].lineCount).toBe(42);
    expect(getBridgedCount('f1')).toBe(42);
  });

  it('同一 CLI 文件连续两次信号不会产生重复条目', () => {
    const { result } = renderHook(() => useFileManagement(), { wrapper: strictWrapper });

    act(() => {
      result.current.applyFileLoaded('cli-1', { ...info, name: 'cli.log' });
      result.current.applyFileLoaded('cli-1', { ...info, name: 'cli.log' });
    });

    expect(result.current.files).toHaveLength(1);
    expect(getBridgedCount('cli-1')).toBe(10);
  });

  it('重新打开关闭文件时，wasOpen 提交前的 fileLoaded 仍被接受', async () => {
    const { result } = renderHook(() => useFileManagement(), { wrapper: strictWrapper });

    act(() => {
      result.current.setFiles([makeFile({ id: 'f1', wasOpen: false })]);
    });

    let accepted = false;
    await act(async () => {
      result.current.handleFileActivate('f1');
      accepted = result.current.applyFileLoaded('f1', { ...info, lineCount: 42 });
      await Promise.resolve();
    });

    expect(accepted).toBe(true);
    expect(result.current.files).toHaveLength(1);
    expect(result.current.files[0]).toMatchObject({ wasOpen: true, lineCount: 42 });
    expect(result.current.activeFileId).toBe('f1');
    expect(getBridgedCount('f1')).toBe(42);
    expect(openFile).toHaveBeenCalledWith('f1', '/tmp/a.log');
  });
});

describe('useFileManagement.reopenFileForRecovery', () => {
  it('重开成功时保持 loading 直到 fileLoaded，并清除旧 bridged count', async () => {
    const { result } = renderHook(() => useFileManagement(), { wrapper: strictWrapper });
    act(() => {
      result.current.setFiles([makeFile()]);
    });
    setBridgedCount('f1', 99);
    vi.mocked(openFile).mockResolvedValueOnce(true);

    let ok = false;
    await act(async () => {
      ok = await result.current.reopenFileForRecovery('f1', '/tmp/a.log');
    });

    expect(ok).toBe(true);
    expect(openFile).toHaveBeenCalledWith('f1', '/tmp/a.log');
    expect(getBridgedCount('f1')).toBeUndefined();
    expect(result.current.loadingFileIds.has('f1')).toBe(true);

    act(() => {
      result.current.applyFileLoaded('f1', { ...info, lineCount: 7 });
      result.current.markFileLoaded('f1');
    });
    expect(result.current.loadingFileIds.has('f1')).toBe(false);
    expect(getBridgedCount('f1')).toBe(7);
  });

  it('缺失或已关闭文件不调用 openFile', async () => {
    const { result } = renderHook(() => useFileManagement(), { wrapper: strictWrapper });
    act(() => {
      result.current.setFiles([makeFile({ id: 'f-closed', wasOpen: false })]);
    });

    await expect(result.current.reopenFileForRecovery('missing', '/tmp/x.log')).resolves.toBe(
      false,
    );
    await expect(result.current.reopenFileForRecovery('f-closed', '/tmp/a.log')).resolves.toBe(
      false,
    );
    expect(openFile).not.toHaveBeenCalled();
  });

  it('openFile 返回 false 或抛错时清理 loading 并返回 false', async () => {
    const consoleError = vi.spyOn(console, 'error').mockImplementation(() => {});
    try {
      const { result } = renderHook(() => useFileManagement(), { wrapper: strictWrapper });
      act(() => {
        result.current.setFiles([
          makeFile(),
          makeFile({ id: 'f2', name: 'b.log', path: '/tmp/b.log' }),
        ]);
      });
      vi.mocked(openFile).mockResolvedValueOnce(false);

      await act(async () => {
        await expect(result.current.reopenFileForRecovery('f1', '/tmp/a.log')).resolves.toBe(false);
      });
      expect(result.current.loadingFileIds.has('f1')).toBe(false);

      vi.mocked(openFile).mockRejectedValueOnce(new Error('boom'));
      await act(async () => {
        await expect(result.current.reopenFileForRecovery('f2', '/tmp/b.log')).resolves.toBe(false);
      });
      expect(result.current.loadingFileIds.has('f2')).toBe(false);
    } finally {
      consoleError.mockRestore();
    }
  });
});

describe('打开文件路径精确去重', () => {
  it('相同 basename 不同目录不误判为已打开文件', () => {
    const prev = [makeFile({ id: 'a', name: 'app.log', path: '/tmp/a/app.log' })];
    expect(findExistingFileByPath(prev, '/tmp/b/app.log', 'app.log')).toBeUndefined();
    expect(findExistingFileByPath(prev, '/tmp/a/app.log', 'app.log')?.id).toBe('a');
  });

  it('路径后缀重叠不误匹配（绝对路径）', () => {
    const prev = [makeFile({ id: 'other', name: 'app.log', path: '/other/logs/app.log' })];
    expect(findExistingFileByPath(prev, '/logs/app.log', 'app.log')).toBeUndefined();
  });

  it('遗留非绝对路径条目保持 basename 兼容匹配；裸文件名 target 仍可匹配', () => {
    const legacy = [makeFile({ id: 'legacy', name: 'app.log', path: 'app.log' })];
    expect(findExistingFileByPath(legacy, '/logs/app.log', 'app.log')?.id).toBe('legacy');

    const absolute = [makeFile({ id: 'abs', name: 'app.log', path: '/logs/app.log' })];
    expect(findExistingFileByPath(absolute, 'app.log', 'app.log')?.id).toBe('abs');
    expect(findExistingFileByPath(absolute, 'logs/app.log', 'app.log')?.id).toBe('abs');
  });

  it('Unix 大小写敏感：仅大小写不同的路径不得误判为已打开文件', () => {
    const prev = [makeFile({ id: 'upper', name: 'App.log', path: '/tmp/App.log' })];
    expect(findExistingFileByPath(prev, '/tmp/app.log', 'app.log')).toBeUndefined();
    expect(findExistingFileByPath(prev, '/tmp/App.log', 'App.log')?.id).toBe('upper');
  });

  it('Unix 反斜杠是合法文件名字符：不得与路径分隔符混淆', () => {
    const prev = [makeFile({ id: 'bs', name: 'a\\b.log', path: '/tmp/a\\b.log' })];
    expect(findExistingFileByPath(prev, '/tmp/a/b.log', 'b.log')).toBeUndefined();
    expect(findExistingFileByPath(prev, '/tmp/a\\b.log', 'a\\b.log')?.id).toBe('bs');
  });

  it('handleOpenFileByPath 对同名不同目录打开新文件而非激活旧文件', () => {
    const { result } = renderHook(() => useFileManagement(), { wrapper: strictWrapper });
    act(() => {
      result.current.setFiles([makeFile({ id: 'a', name: 'app.log', path: '/tmp/a/app.log' })]);
    });
    act(() => {
      result.current.handleOpenFileByPath('/tmp/b/app.log', 'app.log');
    });
    expect(result.current.files.map((f) => f.path)).toEqual(['/tmp/a/app.log', '/tmp/b/app.log']);
    expect(result.current.activeFileId).toBe(result.current.files[1].id);

    const firstId = result.current.files[0].id;
    act(() => {
      result.current.handleOpenFileByPath('/tmp/a/app.log', 'app.log');
    });
    expect(result.current.files).toHaveLength(2);
    expect(result.current.activeFileId).toBe(firstId);
  });
});

describe('addNewFiles 多文件打开', () => {
  it('多文件选择/上传时全部发起 openFile 并进入 loading，仅激活第一个', async () => {
    const { result } = renderHook(() => useFileManagement(), { wrapper: strictWrapper });
    await act(async () => {
      result.current.addNewFiles(
        [
          { name: 'a.log', path: '/tmp/a.log' },
          { name: 'b.log', path: '/tmp/b.log' },
          { name: 'c.log', path: '/tmp/c.log' },
        ],
        true,
      );
      await Promise.resolve();
      await Promise.resolve();
    });

    expect(result.current.files.map((file) => file.name)).toEqual(['a.log', 'b.log', 'c.log']);
    const ids = result.current.files.map((file) => file.id);
    expect(openFile).toHaveBeenCalledTimes(3);
    expect(openFile).toHaveBeenNthCalledWith(1, ids[0], '/tmp/a.log');
    expect(openFile).toHaveBeenNthCalledWith(2, ids[1], '/tmp/b.log');
    expect(openFile).toHaveBeenNthCalledWith(3, ids[2], '/tmp/c.log');
    expect(ids.every((id) => result.current.loadingFileIds.has(id))).toBe(true);
    expect(result.current.activeFileId).toBe(ids[0]);
  });

  it('非首个文件普通打开失败只清理该文件 loading，不影响其他打开中文件', async () => {
    const consoleError = vi.spyOn(console, 'error').mockImplementation(() => {});
    try {
      let calls = 0;
      vi.mocked(openFile).mockImplementation(async () => {
        calls += 1;
        return calls !== 2;
      });
      const { result } = renderHook(() => useFileManagement(), { wrapper: strictWrapper });
      await act(async () => {
        result.current.addNewFiles(
          [
            { name: 'ok.log', path: '/tmp/ok.log' },
            { name: 'bad.log', path: '/tmp/bad.log' },
            { name: 'late.log', path: '/tmp/late.log' },
          ],
          true,
        );
        await Promise.resolve();
        await Promise.resolve();
      });
      expect(openFile).toHaveBeenCalledTimes(3);
      const ids = result.current.files.map((file) => file.id);
      expect(result.current.loadingFileIds.has(ids[0])).toBe(true);
      expect(result.current.loadingFileIds.has(ids[1])).toBe(false);
      expect(result.current.loadingFileIds.has(ids[2])).toBe(true);
      expect(result.current.activeFileId).toBe(ids[0]);
    } finally {
      consoleError.mockRestore();
    }
  });
});

describe('打开文件失败时 loading 状态清理', () => {
  it('handleOpenFileByPath 请求抛出异常时清理 loading 状态', async () => {
    const consoleError = vi.spyOn(console, 'error').mockImplementation(() => {});
    try {
      vi.mocked(openFile).mockRejectedValueOnce(new Error('network down'));
      const { result } = renderHook(() => useFileManagement(), { wrapper: strictWrapper });

      await act(async () => {
        result.current.handleOpenFileByPath('/tmp/fail.log', 'fail.log');
        await Promise.resolve();
        await Promise.resolve();
      });

      const id = result.current.files[0]?.id;
      expect(id).toBeTruthy();
      expect(result.current.loadingFileIds.has(id!)).toBe(false);
    } finally {
      consoleError.mockRestore();
    }
  });

  it('handleOpenFileByPath 后端返回 false 时清理 loading 状态', async () => {
    const consoleError = vi.spyOn(console, 'error').mockImplementation(() => {});
    try {
      vi.mocked(openFile).mockResolvedValueOnce(false);
      const { result } = renderHook(() => useFileManagement(), { wrapper: strictWrapper });

      await act(async () => {
        result.current.handleOpenFileByPath('/tmp/missing.log', 'missing.log');
        await Promise.resolve();
        await Promise.resolve();
      });

      const id = result.current.files[0]?.id;
      expect(id).toBeTruthy();
      expect(result.current.loadingFileIds.has(id!)).toBe(false);
    } finally {
      consoleError.mockRestore();
    }
  });

  it('handleFileActivate 请求抛出异常时清理 loading 状态', async () => {
    const consoleError = vi.spyOn(console, 'error').mockImplementation(() => {});
    try {
      vi.mocked(openFile).mockRejectedValueOnce(new Error('backend down'));
      const { result } = renderHook(() => useFileManagement(), { wrapper: strictWrapper });
      act(() => {
        result.current.setFiles([makeFile({ wasOpen: false })]);
      });

      await act(async () => {
        result.current.handleFileActivate('f1');
        await Promise.resolve();
        await Promise.resolve();
      });

      expect(result.current.loadingFileIds.has('f1')).toBe(false);
    } finally {
      consoleError.mockRestore();
    }
  });
});

describe('useFileManagement 关闭文件清理书签缓存', () => {
  it('handleFileRemove 与 handleFileClosed 均使对应文件书签缓存失效', async () => {
    const invalidate = vi.mocked(invalidateBookmarkCache);
    invalidate.mockClear();
    const { result } = renderHook(() => useFileManagement());
    act(() => {
      result.current.setFiles([
        makeFile({ id: 'f1' }),
        makeFile({ id: 'f2', name: 'b.log', path: '/tmp/b.log' }),
      ]);
    });

    act(() => {
      result.current.handleFileRemove('f1');
      result.current.handleFileClosed('f2');
    });

    expect(invalidate).toHaveBeenCalledWith('f1');
    expect(invalidate).toHaveBeenCalledWith('f2');
    await act(async () => {
      await Promise.resolve();
    });
  });
});
