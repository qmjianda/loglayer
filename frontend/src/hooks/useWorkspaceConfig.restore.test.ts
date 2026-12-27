import { act, renderHook, waitFor } from '@testing-library/react';
import { useState } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  getWorkspaceState,
  loadWorkspaceConfig,
  openFile,
  saveWorkspaceConfig,
} from '../bridge_client';
import type { WorkspaceConfig } from '../bridge_client';
import { showToast } from '../components/common/Toast';
import type { FileData } from './useFileManagement';
import { useWorkspaceConfig } from './useWorkspaceConfig';

vi.mock('../bridge_client', () => ({
  getWorkspaceState: vi.fn(),
  loadWorkspaceConfig: vi.fn(),
  openFile: vi.fn(),
  putWorkspaceState: vi.fn(),
  saveWorkspaceConfig: vi.fn(),
}));

vi.mock('../components/common/Toast', () => ({
  showToast: vi.fn(),
}));

type Deferred<T> = {
  promise: Promise<T>;
  resolve: (value: T) => void;
};

const defer = <T>(): Deferred<T> => {
  let resolvePromise: (value: T) => void = () => undefined;
  const promise = new Promise<T>((resolve) => {
    resolvePromise = resolve;
  });
  return { promise, resolve: resolvePromise };
};

const workspaceRoot = { path: '/workspace/.loglayer', name: 'workspace' };

const savedConfig = (path: string): WorkspaceConfig => ({
  version: 2,
  lastModified: '2026-08-18T00:00:00.000Z',
  files: [
    {
      path,
      name: 'app.log',
      size: 12,
      layers: [],
      wasOpen: true,
    },
  ],
  activeFilePath: path,
});

const useRestoreHarness = () => {
  const [files, setFiles] = useState<FileData[]>([]);
  const [activeFileId, setActiveFileId] = useState<string | null>(null);
  const workspace = useWorkspaceConfig({
    workspaceRoot,
    files,
    setFiles,
    activeFileId,
    setActiveFileId,
    activeFilePath: undefined,
    handleFileActivate: vi.fn(),
  });
  return { ...workspace, files, activeFileId, setFiles, setActiveFileId };
};

const userFile = (path: string, id: string): FileData => ({
  id,
  name: path.split('/').pop() || path,
  size: 42,
  lineCount: 3,
  rawCount: 3,
  layers: [],
  isBridged: true,
  path,
  wasOpen: true,
  history: { past: [], future: [] },
});

afterEach(() => {
  vi.clearAllMocks();
});

describe('useWorkspaceConfig 工作区恢复生命周期（fix-workspace-restore-loading-state）', () => {
  it('持久化读取未返回时保持 restoreState=pending，而不是普通空工作区', async () => {
    const config = defer<WorkspaceConfig | null>();
    vi.mocked(getWorkspaceState).mockResolvedValue(null);
    vi.mocked(loadWorkspaceConfig).mockReturnValue(config.promise);

    const { result } = renderHook(() => useRestoreHarness());

    // Given: 工作区已有保存会话，但持久化读取仍未完成
    // Then: 恢复态必须与 files=[] 的普通欢迎态可区分
    expect(result.current.files).toHaveLength(0);
    expect(Reflect.get(result.current, 'restoreState')).toBe('pending');

    await act(async () => {
      config.resolve(null);
    });
  });

  it('文件元数据返回后在 openFile 完成前建立面板数据', async () => {
    const opening = defer<boolean>();
    vi.mocked(getWorkspaceState).mockResolvedValue(null);
    vi.mocked(loadWorkspaceConfig).mockResolvedValue(savedConfig('/workspace/app.log'));
    vi.mocked(openFile).mockReturnValue(opening.promise);

    const { result } = renderHook(() => useRestoreHarness());

    // When: 工作区文件列表返回，文件打开/索引仍未完成
    await waitFor(() => expect(result.current.files).toHaveLength(1));

    // Then: 面板所需的文件元数据已经可用，恢复态已离开 pending
    expect(result.current.files[0]?.name).toBe('app.log');
    expect(result.current.files[0]?.path).toBe('/workspace/app.log');
    expect(Reflect.get(result.current, 'restoreState')).toBe('ready');
    expect(openFile).toHaveBeenCalledTimes(1);

    await act(async () => {
      opening.resolve(true);
    });
  });

  it('没有保存会话时进入 empty，而不是误报恢复中', async () => {
    vi.mocked(getWorkspaceState).mockResolvedValue(null);
    vi.mocked(loadWorkspaceConfig).mockResolvedValue(null);

    const { result } = renderHook(() => useRestoreHarness());

    // When: 持久化状态返回且没有可恢复文件
    await waitFor(() => expect(Reflect.get(result.current, 'restoreState')).toBe('empty'));

    // Then: 普通欢迎态仍由空文件列表表示
    expect(result.current.files).toHaveLength(0);
  });

  it('恢复文件打开失败后保留历史条目且结束恢复态', async () => {
    vi.mocked(getWorkspaceState).mockResolvedValue(null);
    vi.mocked(loadWorkspaceConfig).mockResolvedValue(savedConfig('/workspace/missing.log'));
    vi.mocked(openFile).mockResolvedValue(false);

    const { result } = renderHook(() => useRestoreHarness());

    // When: 保存文件路径已失效，openFile 返回失败
    await waitFor(() => expect(result.current.files[0]?.wasOpen).toBe(false));

    // Then: 文件降级为历史条目，不再暴露永久恢复/加载状态
    expect(result.current.files[0]?.name).toBe('app.log');
    expect(Reflect.get(result.current, 'restoreState')).toBe('ready');
  });

  it('恢复文件打开失败时显示一次错误 toast', async () => {
    vi.mocked(getWorkspaceState).mockResolvedValue(null);
    vi.mocked(loadWorkspaceConfig).mockResolvedValue(savedConfig('/workspace/missing.log'));
    vi.mocked(openFile).mockResolvedValue(false);

    const { result } = renderHook(() => useRestoreHarness());

    await waitFor(() => expect(result.current.files[0]?.wasOpen).toBe(false));

    expect(showToast).toHaveBeenCalledTimes(1);
    expect(showToast).toHaveBeenCalledWith(
      '无法打开文件',
      'error',
      expect.objectContaining({
        description: expect.stringContaining('app.log'),
      }),
    );
  });

  it('恢复文件成功时不显示错误 toast', async () => {
    vi.mocked(getWorkspaceState).mockResolvedValue(null);
    vi.mocked(loadWorkspaceConfig).mockResolvedValue(savedConfig('/workspace/app.log'));
    vi.mocked(openFile).mockResolvedValue(true);

    renderHook(() => useRestoreHarness());

    await waitFor(() => expect(openFile).toHaveBeenCalledTimes(1));
    await act(async () => {
      await Promise.resolve();
    });

    expect(showToast).not.toHaveBeenCalled();
  });

  it('切换工作区后忽略旧工作区的迟到恢复结果', async () => {
    const firstConfig = defer<WorkspaceConfig | null>();
    vi.mocked(getWorkspaceState).mockResolvedValue(null);
    vi.mocked(loadWorkspaceConfig).mockImplementation((path) =>
      Promise.resolve(path.includes('/second/') ? null : firstConfig.promise),
    );

    const useSwitchingHarness = () => {
      const [root, setRoot] = useState({ path: '/first/.loglayer', name: 'first' });
      const [files, setFiles] = useState<FileData[]>([]);
      const [activeFileId, setActiveFileId] = useState<string | null>(null);
      const workspace = useWorkspaceConfig({
        workspaceRoot: root,
        files,
        setFiles,
        activeFileId,
        setActiveFileId,
        activeFilePath: undefined,
        handleFileActivate: vi.fn(),
      });
      return {
        ...workspace,
        files,
        switchWorkspace: () => setRoot({ path: '/second/.loglayer', name: 'second' }),
      };
    };

    const { result } = renderHook(() => useSwitchingHarness());

    await act(async () => {
      result.current.switchWorkspace();
    });
    await waitFor(() => expect(result.current.restoreState).toBe('empty'));

    await act(async () => {
      firstConfig.resolve(savedConfig('/first/app.log'));
    });

    expect(result.current.files).toHaveLength(0);
    expect(result.current.restoreState).toBe('empty');
  });

  it('恢复图层中的非法条目被过滤，缺 config 的图层补空对象', async () => {
    const config = savedConfig('/workspace/app.log');
    config.files![0].layers = [
      null,
      { name: '无类型图层' },
      { id: 'l1', name: '高亮层', type: 'HIGHLIGHT', enabled: true },
    ];
    vi.mocked(getWorkspaceState).mockResolvedValue(null);
    vi.mocked(loadWorkspaceConfig).mockResolvedValue(config);
    vi.mocked(openFile).mockResolvedValue(true);

    const { result } = renderHook(() => useRestoreHarness());

    await waitFor(() => expect(result.current.files).toHaveLength(1));
    const layers = result.current.files[0].layers;
    expect(layers).toHaveLength(1);
    expect(layers[0]).toMatchObject({
      id: 'l1',
      name: '高亮层',
      type: 'HIGHLIGHT',
      enabled: true,
      isCollapsed: true,
      config: {},
    });
  });

  it('图层列表非数组时按空图层恢复，不丢弃整个会话', async () => {
    const config = savedConfig('/workspace/app.log');
    config.files![0].layers = 'broken' as unknown as unknown[];
    vi.mocked(getWorkspaceState).mockResolvedValue(null);
    vi.mocked(loadWorkspaceConfig).mockResolvedValue(config);
    vi.mocked(openFile).mockResolvedValue(true);

    const { result } = renderHook(() => useRestoreHarness());

    await waitFor(() => expect(result.current.files).toHaveLength(1));
    expect(result.current.files[0].layers).toEqual([]);
  });

  it('跳过非法的文件条目，保留其余文件', async () => {
    const config = savedConfig('/workspace/app.log');
    (config.files as unknown[]).unshift(null);
    vi.mocked(getWorkspaceState).mockResolvedValue(null);
    vi.mocked(loadWorkspaceConfig).mockResolvedValue(config);
    vi.mocked(openFile).mockResolvedValue(true);

    const { result } = renderHook(() => useRestoreHarness());

    await waitFor(() => expect(result.current.files).toHaveLength(1));
    expect(result.current.files[0].path).toBe('/workspace/app.log');
  });

  it('files 非数组时按空会话处理，不抛出未捕获异常', async () => {
    const config = savedConfig('/workspace/app.log');
    (config as { files: unknown }).files = { broken: true };
    vi.mocked(getWorkspaceState).mockResolvedValue(null);
    vi.mocked(loadWorkspaceConfig).mockResolvedValue(config);

    const { result } = renderHook(() => useRestoreHarness());

    await waitFor(() => expect(result.current.restoreState).toBe('empty'));
    expect(result.current.files).toHaveLength(0);
  });

  it('恢复图层按 id 去重并清理无效 groupId', async () => {
    const config = savedConfig('/workspace/app.log');
    config.files![0].layers = [
      { id: 'dup', name: 'first', type: 'HIGHLIGHT', enabled: true },
      { id: 'dup', name: 'second', type: 'FILTER', enabled: true },
      { id: 'orphan', name: 'orphan', type: 'HIGHLIGHT', enabled: true, groupId: 'missing' },
      { id: 'notfolder', name: 'notfolder', type: 'HIGHLIGHT', enabled: true },
      {
        id: 'wrong-parent',
        name: 'wrong',
        type: 'HIGHLIGHT',
        enabled: true,
        groupId: 'notfolder',
      },
      { id: 'folder', name: 'folder', type: 'FOLDER', enabled: true },
      { id: 'child', name: 'child', type: 'HIGHLIGHT', enabled: true, groupId: 'folder' },
    ];
    vi.mocked(getWorkspaceState).mockResolvedValue(null);
    vi.mocked(loadWorkspaceConfig).mockResolvedValue(config);
    vi.mocked(openFile).mockResolvedValue(true);

    const { result } = renderHook(() => useRestoreHarness());

    await waitFor(() => expect(result.current.files).toHaveLength(1));
    const layers = result.current.files[0].layers;
    expect(layers.map((layer) => layer.id)).toEqual([
      'dup',
      'orphan',
      'notfolder',
      'wrong-parent',
      'folder',
      'child',
    ]);
    expect(layers.find((layer) => layer.id === 'dup')?.name).toBe('first');
    expect(layers.find((layer) => layer.id === 'orphan')?.groupId).toBeUndefined();
    expect(layers.find((layer) => layer.id === 'wrong-parent')?.groupId).toBeUndefined();
    expect(layers.find((layer) => layer.id === 'child')?.groupId).toBe('folder');
  });
  it('恢复无配置返回前用户已打开文件时不清空用户文件', async () => {
    const config = defer<WorkspaceConfig | null>();
    vi.mocked(getWorkspaceState).mockResolvedValue(null);
    vi.mocked(loadWorkspaceConfig).mockReturnValue(config.promise);

    const { result } = renderHook(() => useRestoreHarness());
    await waitFor(() => expect(loadWorkspaceConfig).toHaveBeenCalledTimes(1));

    act(() => {
      result.current.setFiles([userFile('/user/b.log', 'user-b')]);
      result.current.setActiveFileId('user-b');
    });

    await act(async () => {
      config.resolve(null);
    });

    expect(result.current.files.map((f) => f.path)).toEqual(['/user/b.log']);
    expect(result.current.activeFileId).toBe('user-b');
    expect(Reflect.get(result.current, 'restoreState')).not.toBe('pending');
  });

  it('保存配置迟到返回时不覆盖用户已打开文件且不调用恢复 openFile', async () => {
    const config = defer<WorkspaceConfig | null>();
    vi.mocked(getWorkspaceState).mockResolvedValue(null);
    vi.mocked(loadWorkspaceConfig).mockReturnValue(config.promise);

    const { result } = renderHook(() => useRestoreHarness());
    await waitFor(() => expect(loadWorkspaceConfig).toHaveBeenCalledTimes(1));

    act(() => {
      result.current.setFiles([userFile('/user/b.log', 'user-b')]);
      result.current.setActiveFileId('user-b');
    });

    await act(async () => {
      config.resolve(savedConfig('/workspace/app.log'));
    });

    expect(result.current.files.map((f) => f.path)).toEqual(['/user/b.log']);
    expect(result.current.activeFileId).toBe('user-b');
    expect(openFile).not.toHaveBeenCalled();
  });

  it('切换工作区后重置保存哈希，同样会话内容仍会写入新工作区', async () => {
    vi.mocked(getWorkspaceState).mockResolvedValue(null);
    vi.mocked(loadWorkspaceConfig).mockImplementation(async (path: string) => {
      if (path === '/project') {
        return {
          version: 2,
          lastModified: '2026-08-18T00:00:00.000Z',
          files: [
            {
              path: 'sub/app.log',
              name: 'app.log',
              size: 12,
              layers: [],
              wasOpen: true,
            },
          ],
          activeFilePath: '/project/sub/app.log',
        };
      }
      return null;
    });
    vi.mocked(openFile).mockResolvedValue(true);
    vi.mocked(saveWorkspaceConfig).mockResolvedValue(true);

    const useSwitchingSaveHarness = () => {
      const [root, setRoot] = useState({ path: '/project', name: 'project' });
      const [files, setFiles] = useState<FileData[]>([]);
      const [activeFileId, setActiveFileId] = useState<string | null>(null);
      const activeFilePath = files.find((file) => file.id === activeFileId)?.path;
      const workspace = useWorkspaceConfig({
        workspaceRoot: root,
        files,
        setFiles,
        activeFileId,
        setActiveFileId,
        activeFilePath,
        handleFileActivate: vi.fn(),
      });
      return {
        ...workspace,
        files,
        setFiles,
        setActiveFileId,
        switchToSub: () => setRoot({ path: '/project/sub', name: 'sub' }),
      };
    };

    const { result } = renderHook(() => useSwitchingSaveHarness());
    await waitFor(() => expect(result.current.files).toHaveLength(1));
    expect(result.current.files[0].path).toBe('/project/sub/app.log');

    act(() => {
      result.current.switchToSub();
    });
    await waitFor(() => expect(Reflect.get(result.current, 'restoreState')).toBe('empty'));

    act(() => {
      result.current.setFiles([userFile('/project/sub/app.log', 'user-sub')]);
      result.current.setActiveFileId('user-sub');
    });
    let saved = false;
    await act(async () => {
      saved = await result.current.saveConfig();
    });

    expect(saved).toBe(true);
    expect(saveWorkspaceConfig).toHaveBeenCalledWith(
      '/project/sub',
      expect.objectContaining({ activeFilePath: '/project/sub/app.log' }),
    );
  });

  it('Unix 相对路径中的字面反斜杠不作为分隔符改写', async () => {
    vi.mocked(getWorkspaceState).mockResolvedValue(null);
    vi.mocked(loadWorkspaceConfig).mockResolvedValue(savedConfig('logs/a\\b.log'));
    vi.mocked(openFile).mockResolvedValue(true);

    const { result } = renderHook(() => useRestoreHarness());

    await waitFor(() => expect(result.current.files).toHaveLength(1));
    expect(result.current.files[0]?.path).toBe('/workspace/logs/a\\b.log');
  });

  it('布局读取未返回时用户已打开文件，迟到布局结果不覆盖用户状态', async () => {
    const layout = defer<string | null>();
    vi.mocked(getWorkspaceState).mockReturnValue(layout.promise);
    vi.mocked(loadWorkspaceConfig).mockResolvedValue(savedConfig('/workspace/app.log'));

    const { result } = renderHook(() => useRestoreHarness());
    await waitFor(() => expect(getWorkspaceState).toHaveBeenCalledTimes(1));

    act(() => {
      result.current.setFiles([userFile('/user/b.log', 'user-b')]);
      result.current.setActiveFileId('user-b');
    });

    await act(async () => {
      layout.resolve(null);
    });

    expect(result.current.files.map((f) => f.path)).toEqual(['/user/b.log']);
    expect(result.current.activeFileId).toBe('user-b');
    expect(loadWorkspaceConfig).not.toHaveBeenCalled();
    expect(openFile).not.toHaveBeenCalled();
  });
});
