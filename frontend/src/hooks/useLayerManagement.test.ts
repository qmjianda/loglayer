/**
 * applyPreset 预设应用结构完整性验收测试（layer-interaction-redesign BUG 修复）
 *
 * 追溯 spec: right-inspector-panel → "图层预设管理"
 * BUG 复现：默认预设含 FOLDER + 子图层，应用后子图层 groupId 指向不存在的
 * FOLDER → 列表按 groupId 递归渲染时不可见，但数据生效（文本被过滤）。
 *
 * 修复验收：
 * - 应用含 FOLDER 的预设后，FOLDER 被创建，子图层挂在 FOLDER 下（可见）
 * - 应用不含 FOLDER 的预设后，子图层为顶层（groupId=undefined，可见）
 * - 合并语义保持：同 kind 同 name 图层启用而非重复添加
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { renderHook, act } from '@testing-library/react';
import { useLayerManagement } from './useLayerManagement';
import { LayerType } from '../types';
import type { LayerRegistryEntry, LogLayer, LayerPreset, FileData } from '../types';

const { mockRegistry } = vi.hoisted(() => ({
  mockRegistry: {} as Record<string, LayerRegistryEntry>,
}));

vi.mock('./useLayerRegistry', () => ({
  useLayerRegistry: () => ({ registry: mockRegistry, loading: false, refresh: vi.fn() }),
}));

const makeFile = (layers: LogLayer[]): FileData => ({
  id: 'f1',
  name: 'app.log',
  path: '/logs/app.log',
  size: 1024,
  lineCount: 100,
  rawCount: 100,
  layers,
  isBridged: true,
});

const baseProps = (file: FileData) => ({
  activeFileId: file.id,
  activeFile: file,
  files: [file],
  setFiles: vi.fn(),
  searchQuery: '',
  searchConfig: { regex: false, caseSensitive: false },
});

const folderPreset: LayerPreset = {
  id: 'p1',
  name: '默认预设',
  layers: [
    {
      id: 'folder-1',
      name: '系统日志',
      type: LayerType.FOLDER,
      enabled: true,
      isCollapsed: false,
      config: {},
    },
    {
      id: '1',
      name: '仅限错误',
      type: LayerType.LEVEL,
      enabled: true,
      groupId: 'folder-1',
      config: { levels: ['ERROR', 'FATAL'] },
    },
  ],
};

describe('applyPreset 预设应用（图层预设管理）', () => {
  it('应用含 FOLDER 的预设：FOLDER 被创建，子图层挂在其下（不产生孤儿）', () => {
    const file = makeFile([]);
    const props = baseProps(file);
    const { result } = renderHook(() => useLayerManagement(props));

    act(() => {
      result.current.applyPreset(folderPreset);
    });

    // 捕获 setFiles 更新后的 layers
    const setFilesCall = props.setFiles.mock.calls[0][0];
    let applied: LogLayer[] = [];
    act(() => {
      applied = setFilesCall([file]).find((f: FileData) => f.id === 'f1').layers;
    });

    const folder = applied.find((l) => l.type === LayerType.FOLDER);
    expect(folder).toBeTruthy();

    const child = applied.find((l) => l.name === '仅限错误');
    expect(child).toBeTruthy();
    expect(child?.groupId).toBe(folder?.id);
  });

  it('应用后子图层可通过文件夹渲染链路到达（无 groupId 指向不存在的父节点）', () => {
    const file = makeFile([]);
    const props = baseProps(file);
    const { result } = renderHook(() => useLayerManagement(props));

    act(() => {
      result.current.applyPreset(folderPreset);
    });

    const setFilesCall = props.setFiles.mock.calls[0][0];
    let applied: LogLayer[] = [];
    act(() => {
      applied = setFilesCall([file]).find((f: FileData) => f.id === 'f1').layers;
    });

    const folderIds = new Set(applied.filter((l) => l.type === LayerType.FOLDER).map((l) => l.id));
    applied.forEach((l) => {
      if (l.groupId !== undefined) {
        expect(folderIds.has(l.groupId)).toBe(true);
      }
    });
  });

  it('当前文件已有同名 FOLDER 时，子图层挂到已存在的 FOLDER（合并语义）', () => {
    const existingFolder: LogLayer = {
      id: 'existing-folder',
      name: '系统日志',
      type: LayerType.FOLDER,
      enabled: true,
      isCollapsed: false,
      config: {},
    };
    const file = makeFile([existingFolder]);
    const props = baseProps(file);
    const { result } = renderHook(() => useLayerManagement(props));

    act(() => {
      result.current.applyPreset(folderPreset);
    });

    const setFilesCall = props.setFiles.mock.calls[0][0];
    let applied: LogLayer[] = [];
    act(() => {
      applied = setFilesCall([file]).find((f: FileData) => f.id === 'f1').layers;
    });

    // 不重复创建同名 FOLDER
    const folders = applied.filter((l) => l.type === LayerType.FOLDER);
    expect(folders).toHaveLength(1);

    const child = applied.find((l) => l.name === '仅限错误');
    expect(child?.groupId).toBe('existing-folder');
  });
});

const validPresetLayer = (id = 'p-layer-1'): LogLayer => ({
  id,
  name: '高亮层',
  type: LayerType.HIGHLIGHT,
  enabled: true,
  isCollapsed: false,
  config: { query: 'ERROR' },
});

describe('applyPreset 嵌套文件夹映射（fix-preset-nested-folder-group）', () => {
  it('应用含嵌套 FOLDER 的预设：内层文件夹重新映射 groupId，不产生不可见孤儿', () => {
    const nestedPreset: LayerPreset = {
      id: 'nested',
      name: '嵌套预设',
      layers: [
        {
          id: 'outer-old',
          name: '外层',
          type: LayerType.FOLDER,
          enabled: true,
          isCollapsed: false,
          config: {},
        },
        {
          id: 'inner-old',
          name: '内层',
          type: LayerType.FOLDER,
          enabled: true,
          isCollapsed: false,
          groupId: 'outer-old',
          config: {},
        },
        {
          id: 'child-old',
          name: '错误高亮',
          type: LayerType.HIGHLIGHT,
          enabled: true,
          groupId: 'inner-old',
          config: { query: 'ERROR' },
        },
      ],
    };
    const file = makeFile([]);
    const props = baseProps(file);
    const { result } = renderHook(() => useLayerManagement(props));

    act(() => {
      result.current.applyPreset(nestedPreset);
    });

    const setFilesCall = props.setFiles.mock.calls[0][0];
    let applied: LogLayer[] = [];
    act(() => {
      applied = setFilesCall([file]).find((f: FileData) => f.id === 'f1').layers;
    });

    const outer = applied.find((l) => l.name === '外层');
    const inner = applied.find((l) => l.name === '内层');
    const child = applied.find((l) => l.name === '错误高亮');
    expect(outer).toBeTruthy();
    expect(inner).toBeTruthy();
    expect(child).toBeTruthy();
    expect(inner?.groupId).toBe(outer?.id);
    expect(child?.groupId).toBe(inner?.id);
    // 所有 groupId 必须指向存在的 FOLDER，确保 LayersPanel 递归渲染可见
    const folderIds = new Set(applied.filter((l) => l.type === LayerType.FOLDER).map((l) => l.id));
    applied.forEach((l) => {
      if (l.groupId !== undefined) {
        expect(folderIds.has(l.groupId)).toBe(true);
      }
    });
  });
});

describe('applyPreset 预设数组乱序容错', () => {
  it('子图层先于父 FOLDER 出现时仍映射到实际父节点', () => {
    const reversedPreset: LayerPreset = {
      id: 'reversed',
      name: '乱序预设',
      layers: [
        {
          id: 'child-old',
          name: '错误高亮',
          type: LayerType.HIGHLIGHT,
          enabled: true,
          groupId: 'folder-old',
          config: { query: 'ERROR' },
        },
        {
          id: 'folder-old',
          name: '分组',
          type: LayerType.FOLDER,
          enabled: true,
          isCollapsed: false,
          config: {},
        },
      ],
    };
    const file = makeFile([]);
    const props = baseProps(file);
    const { result } = renderHook(() => useLayerManagement(props));

    act(() => {
      result.current.applyPreset(reversedPreset);
    });

    const setFilesCall = props.setFiles.mock.calls[0][0];
    let applied: LogLayer[] = [];
    act(() => {
      applied = setFilesCall([file]).find((f: FileData) => f.id === 'f1').layers;
    });

    const folder = applied.find((l) => l.name === '分组');
    const child = applied.find((l) => l.name === '错误高亮');
    expect(folder).toBeTruthy();
    expect(child?.groupId).toBe(folder?.id);
  });
});

describe('系统托管图层防护', () => {
  it('addLayer 拒绝添加系统托管图层且不修改文件图层', () => {
    mockRegistry.BOOKMARK = {
      type: 'BOOKMARK',
      display_name: '书签图层',
      description: '',
      icon: 'bookmark',
      is_builtin: true,
      is_system_managed: true,
      ui_schema: [],
    };
    try {
      const file = makeFile([]);
      const props = baseProps(file);
      const { result } = renderHook(() => useLayerManagement(props));

      act(() => {
        result.current.addLayer(LayerType.BOOKMARK);
      });

      expect(props.setFiles).not.toHaveBeenCalled();
    } finally {
      delete mockRegistry.BOOKMARK;
    }
  });
});

describe('preset 持久化边界容错（localStorage 外部输入）', () => {
  beforeEach(() => {
    localStorage.clear();
  });

  it('非数组预设数据不崩溃，回退到系统默认预设', () => {
    localStorage.setItem('loglayer_presets', JSON.stringify({ foo: 'bar' }));
    const file = makeFile([]);

    const { result } = renderHook(() => useLayerManagement(baseProps(file)));

    expect(result.current.presets.some((p) => p.id === 'system-default-preset')).toBe(true);
  });

  it('丢弃缺少 layers 的预设，保留合法预设', () => {
    localStorage.setItem(
      'loglayer_presets',
      JSON.stringify([
        { id: 'bad', name: '坏预设' },
        { id: 'good', name: '好预设', layers: [validPresetLayer()] },
      ]),
    );
    const file = makeFile([]);

    const { result } = renderHook(() => useLayerManagement(baseProps(file)));

    expect(result.current.presets.find((p) => p.id === 'bad')).toBeUndefined();
    expect(result.current.presets.find((p) => p.id === 'good')).toBeTruthy();
  });

  it('过滤预设中的 null / 缺 type 图层，保留合法图层', () => {
    localStorage.setItem(
      'loglayer_presets',
      JSON.stringify([
        {
          id: 'mixed',
          name: '混合预设',
          layers: [null, { name: '无类型图层' }, validPresetLayer('ok-layer')],
        },
      ]),
    );
    const file = makeFile([]);

    const { result } = renderHook(() => useLayerManagement(baseProps(file)));

    const mixed = result.current.presets.find((p) => p.id === 'mixed');
    expect(mixed?.layers).toHaveLength(1);
    expect(mixed?.layers[0].id).toBe('ok-layer');
    expect(mixed?.layers[0].config).toEqual({ query: 'ERROR' });
  });

  it('localStorage 不可用时使用默认预设且不抛出 effect 异常', () => {
    const getItem = vi.spyOn(Storage.prototype, 'getItem').mockImplementation(() => {
      throw new Error('storage denied');
    });
    const setItem = vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
      throw new Error('storage denied');
    });
    try {
      const file = makeFile([]);
      const { result } = renderHook(() => useLayerManagement(baseProps(file)));
      expect(result.current.presets.some((p) => p.id === 'system-default-preset')).toBe(true);
    } finally {
      getItem.mockRestore();
      setItem.mockRestore();
    }
  });
});

describe('toggleLayer 文件夹启停级联（图层选中与重命名语义）', () => {
  it('关闭文件夹时 FILTER 子图层 enabled 同步为 false（后端不再过滤）', () => {
    const folder = {
      id: 'f1',
      name: '生产过滤',
      type: LayerType.FOLDER,
      enabled: true,
      isCollapsed: false,
      config: {},
    } as LogLayer;
    const filter = {
      id: 'l1',
      name: '仅限错误',
      type: LayerType.FILTER,
      enabled: true,
      groupId: 'f1',
      config: { query: 'ERROR' },
    } as LogLayer;
    const file = makeFile([folder, filter]);
    const props = baseProps(file);
    const { result } = renderHook(() => useLayerManagement(props));

    act(() => {
      result.current.toggleLayer('f1');
    });

    const setFilesCall = props.setFiles.mock.calls[0][0];
    let updated: LogLayer[] = [];
    act(() => {
      updated = setFilesCall([file]).find((f: FileData) => f.id === 'f1').layers;
    });

    expect(updated.find((l) => l.id === 'f1')?.enabled).toBe(false);
    expect(updated.find((l) => l.id === 'l1')?.enabled).toBe(false);
  });

  it('再次打开文件夹时 FILTER 子图层 enabled 同步为 true', () => {
    const folder = {
      id: 'f1',
      name: '生产过滤',
      type: LayerType.FOLDER,
      enabled: false,
      isCollapsed: false,
      config: {},
    } as LogLayer;
    const filter = {
      id: 'l1',
      name: '仅限错误',
      type: LayerType.FILTER,
      enabled: false,
      groupId: 'f1',
      config: { query: 'ERROR' },
    } as LogLayer;
    const file = makeFile([folder, filter]);
    const props = baseProps(file);
    const { result } = renderHook(() => useLayerManagement(props));

    act(() => {
      result.current.toggleLayer('f1');
    });

    const setFilesCall = props.setFiles.mock.calls[0][0];
    let updated: LogLayer[] = [];
    act(() => {
      updated = setFilesCall([file]).find((f: FileData) => f.id === 'f1').layers;
    });

    expect(updated.find((l) => l.id === 'f1')?.enabled).toBe(true);
    expect(updated.find((l) => l.id === 'l1')?.enabled).toBe(true);
  });

  it('切换普通图层（非文件夹）只影响自身', () => {
    const layer = {
      id: 'l1',
      name: '高亮',
      type: LayerType.HIGHLIGHT,
      enabled: true,
      config: { query: 'ERROR' },
    } as LogLayer;
    const file = makeFile([layer]);
    const props = baseProps(file);
    const { result } = renderHook(() => useLayerManagement(props));

    act(() => {
      result.current.toggleLayer('l1');
    });

    const setFilesCall = props.setFiles.mock.calls[0][0];
    let updated: LogLayer[] = [];
    act(() => {
      updated = setFilesCall([file]).find((f: FileData) => f.id === 'f1').layers;
    });

    expect(updated.find((l) => l.id === 'l1')?.enabled).toBe(false);
  });

  describe('applyPreset 类型兼容性（preset-layer-compatibility）', () => {
    it('registry 非空时跳过未知类型与系统托管图层', () => {
      mockRegistry.HIGHLIGHT = {
        type: 'HIGHLIGHT',
        display_name: '高亮',
        description: '',
        icon: 'highlight',
        ui_schema: [],
        is_builtin: true,
      };
      mockRegistry.BOOKMARK = {
        type: 'BOOKMARK',
        display_name: '书签',
        description: '',
        icon: 'bookmark',
        ui_schema: [],
        is_builtin: true,
        is_system_managed: true,
      };
      try {
        const preset: LayerPreset = {
          id: 'compat',
          name: '兼容预设',
          layers: [
            {
              id: 'folder',
              name: '分组',
              type: LayerType.FOLDER,
              enabled: true,
              config: {},
            },
            {
              id: 'highlight',
              name: '高亮层',
              type: LayerType.HIGHLIGHT,
              enabled: true,
              groupId: 'folder',
              config: { query: 'ERROR' },
            },
            {
              id: 'removed',
              name: '已删除图层',
              type: 'REMOVED' as LayerType,
              enabled: true,
              config: {},
            },
            {
              id: 'bookmark',
              name: '系统书签',
              type: LayerType.BOOKMARK,
              enabled: true,
              config: {},
            },
          ],
        };
        const file = makeFile([]);
        const props = baseProps(file);
        const { result } = renderHook(() => useLayerManagement(props));

        act(() => {
          result.current.applyPreset(preset);
        });

        const setFilesCall = props.setFiles.mock.calls[0][0];
        let applied: LogLayer[] = [];
        act(() => {
          applied = setFilesCall([file]).find((f: FileData) => f.id === 'f1').layers;
        });

        expect(applied.some((layer) => layer.name === '已删除图层')).toBe(false);
        expect(applied.some((layer) => layer.name === '系统书签')).toBe(false);
        const folder = applied.find((layer) => layer.type === LayerType.FOLDER);
        const highlight = applied.find((layer) => layer.name === '高亮层');
        expect(folder).toBeTruthy();
        expect(highlight?.groupId).toBe(folder?.id);
      } finally {
        delete mockRegistry.HIGHLIGHT;
        delete mockRegistry.BOOKMARK;
      }
    });

    it('registry 为空时保持旧行为，不因类型过滤跳过图层', () => {
      expect(Object.keys(mockRegistry)).toHaveLength(0);
      const preset: LayerPreset = {
        id: 'legacy',
        name: '旧预设',
        layers: [
          {
            id: 'legacy-layer',
            name: '旧类型',
            type: 'LEGACY' as LayerType,
            enabled: true,
            config: {},
          },
        ],
      };
      const file = makeFile([]);
      const props = baseProps(file);
      const { result } = renderHook(() => useLayerManagement(props));

      act(() => {
        result.current.applyPreset(preset);
      });

      const setFilesCall = props.setFiles.mock.calls[0][0];
      let applied: LogLayer[] = [];
      act(() => {
        applied = setFilesCall([file]).find((f: FileData) => f.id === 'f1').layers;
      });
      expect(applied.some((layer) => layer.name === '旧类型')).toBe(true);
    });
  });
});

describe('selectedLayerId 生命周期与当前文件一致性', () => {
  const layer: LogLayer = {
    id: 'l1',
    name: '高亮层',
    type: LayerType.HIGHLIGHT,
    enabled: true,
    config: { query: 'ERROR' },
  };

  it('切换激活文件时清空选中，即使新文件存在同 id 图层', () => {
    const fileA = makeFile([layer]);
    const fileB: FileData = { ...makeFile([layer]), id: 'f2', name: 'b.log', path: '/logs/b.log' };
    const { result, rerender } = renderHook(({ file }) => useLayerManagement(baseProps(file)), {
      initialProps: { file: fileA },
    });

    act(() => {
      result.current.setSelectedLayerId('l1');
    });
    expect(result.current.selectedLayerId).toBe('l1');

    rerender({ file: fileB });
    expect(result.current.selectedLayerId).toBeNull();
  });

  it('选中图层从当前文件消失后自动清空', () => {
    const file = makeFile([layer]);
    const { result, rerender } = renderHook(
      ({ current }) => useLayerManagement(baseProps(current)),
      { initialProps: { current: file } },
    );

    act(() => {
      result.current.setSelectedLayerId('l1');
    });
    expect(result.current.selectedLayerId).toBe('l1');

    rerender({ current: { ...file, layers: [] } });
    expect(result.current.selectedLayerId).toBeNull();
  });
});

describe('等级图层默认名称术语统一', () => {
  it('addLayer(LEVEL) 默认名称为“等级”', () => {
    mockRegistry.LEVEL = {
      type: 'LEVEL',
      display_name: '等级图层',
      description: '按日志等级进行过滤',
      icon: 'level',
      is_builtin: true,
      ui_schema: [
        {
          name: 'levels',
          type: 'multiselect',
          display_name: '选择等级',
          value: ['INFO', 'ERROR'],
          options: ['INFO', 'ERROR'],
        },
      ],
    };
    try {
      const file = makeFile([]);
      const props = baseProps(file);
      const { result } = renderHook(() => useLayerManagement(props));

      act(() => {
        result.current.addLayer(LayerType.LEVEL);
      });

      const setFilesCall = props.setFiles.mock.calls[0][0];
      let applied: LogLayer[] = [];
      act(() => {
        applied = setFilesCall([file]).find((f: FileData) => f.id === 'f1').layers;
      });
      expect(applied).toHaveLength(1);
      expect(applied[0].name).toBe('等级');
    } finally {
      delete mockRegistry.LEVEL;
    }
  });
});

describe('嵌套文件夹启停递归级联', () => {
  const nestedLayers = (): LogLayer[] => [
    {
      id: 'f1',
      name: '外层',
      type: LayerType.FOLDER,
      enabled: true,
      isCollapsed: false,
      config: {},
    },
    {
      id: 'f2',
      name: '内层',
      type: LayerType.FOLDER,
      enabled: true,
      groupId: 'f1',
      isCollapsed: false,
      config: {},
    },
    {
      id: 'l1',
      name: '孙过滤',
      type: LayerType.FILTER,
      enabled: true,
      groupId: 'f2',
      config: { query: 'ERROR' },
    },
    {
      id: 'l2',
      name: '顶层过滤',
      type: LayerType.FILTER,
      enabled: true,
      config: { query: 'WARN' },
    },
  ];

  it('关闭外层文件夹递归禁用所有后代，顶层图层不受影响', () => {
    const file = makeFile(nestedLayers());
    const props = baseProps(file);
    const { result } = renderHook(() => useLayerManagement(props));

    act(() => {
      result.current.toggleLayer('f1');
    });

    const setFilesCall = props.setFiles.mock.calls[0][0];
    let updated: LogLayer[] = [];
    act(() => {
      updated = setFilesCall([file]).find((f: FileData) => f.id === 'f1').layers;
    });
    const byId = Object.fromEntries(updated.map((l) => [l.id, l]));
    expect(byId.f1.enabled).toBe(false);
    expect(byId.f2.enabled).toBe(false);
    expect(byId.l1.enabled).toBe(false);
    expect(byId.l2.enabled).toBe(true);
  });

  it('重新启用外层文件夹递归恢复所有后代', () => {
    const disabled = nestedLayers().map((l) => (l.id === 'l2' ? l : { ...l, enabled: false }));
    const file = makeFile(disabled);
    const props = baseProps(file);
    const { result } = renderHook(() => useLayerManagement(props));

    act(() => {
      result.current.toggleLayer('f1');
    });

    const setFilesCall = props.setFiles.mock.calls[0][0];
    let updated: LogLayer[] = [];
    act(() => {
      updated = setFilesCall([file]).find((f: FileData) => f.id === 'f1').layers;
    });
    const byId = Object.fromEntries(updated.map((l) => [l.id, l]));
    expect(byId.f1.enabled).toBe(true);
    expect(byId.f2.enabled).toBe(true);
    expect(byId.l1.enabled).toBe(true);
    expect(byId.l2.enabled).toBe(true);
  });
});

describe('删除嵌套文件夹递归清理', () => {
  const makeNested = (): LogLayer[] => [
    {
      id: 'f1',
      name: '外层',
      type: LayerType.FOLDER,
      enabled: true,
      isCollapsed: false,
      config: {},
    },
    {
      id: 'f2',
      name: '内层',
      type: LayerType.FOLDER,
      enabled: true,
      groupId: 'f1',
      isCollapsed: false,
      config: {},
    },
    {
      id: 'l1',
      name: '孙过滤',
      type: LayerType.FILTER,
      enabled: true,
      groupId: 'f2',
      config: { query: 'ERROR' },
    },
    {
      id: 'top',
      name: '顶层',
      type: LayerType.HIGHLIGHT,
      enabled: true,
      config: { query: 'WARN' },
    },
  ];

  it('删除外层文件夹同时移除所有嵌套后代并保留顶层', () => {
    const file = makeFile(makeNested());
    const props = baseProps(file);
    const { result } = renderHook(() => useLayerManagement(props));

    act(() => {
      result.current.removeLayer('f1');
    });

    const setFilesCall = props.setFiles.mock.calls[0][0];
    let updated: LogLayer[] = [];
    act(() => {
      updated = setFilesCall([file]).find((f: FileData) => f.id === 'f1').layers;
    });
    expect(updated.map((l) => l.id)).toEqual(['top']);
  });

  it('删除孙图层只移除自身，父/外层文件夹保留', () => {
    const file = makeFile(makeNested());
    const props = baseProps(file);
    const { result } = renderHook(() => useLayerManagement(props));

    act(() => {
      result.current.removeLayer('l1');
    });

    const setFilesCall = props.setFiles.mock.calls[0][0];
    let updated: LogLayer[] = [];
    act(() => {
      updated = setFilesCall([file]).find((f: FileData) => f.id === 'f1').layers;
    });
    expect(updated.map((l) => l.id)).toEqual(['f1', 'f2', 'top']);
  });
});

describe('预设保存状态定时器', () => {
  beforeEach(() => {
    localStorage.clear();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it('连续保存时旧定时器不提前清除新的已保存状态', () => {
    vi.useFakeTimers();
    const file = makeFile([]);
    const { result } = renderHook(() => useLayerManagement(baseProps(file)));

    act(() => {
      result.current.handleSavePresetWithName('预设 A');
    });
    expect(result.current.saveStatus).toBe('saved');

    act(() => {
      vi.advanceTimersByTime(800);
    });
    act(() => {
      result.current.handleSavePresetWithName('预设 B');
    });
    expect(result.current.saveStatus).toBe('saved');

    act(() => {
      vi.advanceTimersByTime(800);
    });
    expect(result.current.saveStatus).toBe('saved');

    act(() => {
      vi.advanceTimersByTime(300);
    });
    expect(result.current.saveStatus).toBe('idle');
  });
});
