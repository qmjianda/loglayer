import { StrictMode, type ReactNode } from 'react';
import { act, renderHook } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';
import type { FileLoadedInfo } from './useBridge';
import {
  clearBridgedCount,
  getBridgedCount,
  mergeFileLoaded,
  useFileManagement,
  type FileData,
} from './useFileManagement';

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
});
