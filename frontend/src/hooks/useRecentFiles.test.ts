import { beforeEach, describe, expect, it } from 'vitest';
import { act, renderHook } from '@testing-library/react';
import { useRecentFiles } from './useRecentFiles';

describe('useRecentFiles', () => {
  beforeEach(() => localStorage.clear());

  it('按路径去重并移动到顶部，持久化到 localStorage', () => {
    const { result } = renderHook(() => useRecentFiles());
    act(() => result.current.addRecentFile('/logs/a.log', 'a.log'));
    act(() => result.current.addRecentFile('/logs/b.log', 'b.log'));
    act(() => result.current.addRecentFile('/logs/a.log', 'a.log'));

    expect(result.current.recentFiles.map((file) => file.name)).toEqual(['a.log', 'b.log']);
    expect(JSON.parse(localStorage.getItem('loglayer_recent_files')!)).toHaveLength(2);
  });

  it('限制最多 12 条并支持移除/清空', () => {
    const { result } = renderHook(() => useRecentFiles());
    act(() => {
      for (let i = 0; i < 15; i++) result.current.addRecentFile(`/logs/${i}.log`, `${i}.log`);
    });
    expect(result.current.recentFiles).toHaveLength(12);
    expect(result.current.recentFiles[0].name).toBe('14.log');

    act(() => result.current.removeRecentFile('/logs/14.log'));
    expect(result.current.recentFiles.some((file) => file.path === '/logs/14.log')).toBe(false);

    act(() => result.current.clearRecentFiles());
    expect(result.current.recentFiles).toEqual([]);
    expect(localStorage.getItem('loglayer_recent_files')).toBeNull();
  });

  it('重新挂载从 localStorage 恢复', () => {
    const first = renderHook(() => useRecentFiles());
    act(() => first.result.current.addRecentFile('/logs/a.log', 'a.log'));
    first.unmount();
    const second = renderHook(() => useRecentFiles());
    expect(second.result.current.recentFiles[0].path).toBe('/logs/a.log');
  });

  it('读取时过滤脏数据、trim 并按路径去重', () => {
    localStorage.setItem(
      'loglayer_recent_files',
      JSON.stringify([
        { path: ' /logs/a.log ', name: ' a.log ', lastOpened: 123 },
        { path: '/logs/a.log', name: 'duplicate', lastOpened: 456 },
        { path: '', name: 'empty path' },
        { path: '/logs/b.log', name: '' },
        { path: '/logs/c.log', name: 'c.log', lastOpened: 'bad' },
        { path: '/logs/d.log', name: 'd.log', lastOpened: -1 },
        null,
        'bad',
      ]),
    );

    const { result } = renderHook(() => useRecentFiles());
    expect(result.current.recentFiles).toEqual([
      { path: '/logs/a.log', name: 'a.log', lastOpened: 123 },
      { path: '/logs/c.log', name: 'c.log', lastOpened: 0 },
      { path: '/logs/d.log', name: 'd.log', lastOpened: 0 },
    ]);
  });

  it('非数组载荷回退空列表', () => {
    localStorage.setItem('loglayer_recent_files', JSON.stringify({ path: '/logs/a.log' }));
    const { result } = renderHook(() => useRecentFiles());
    expect(result.current.recentFiles).toEqual([]);
  });
});
