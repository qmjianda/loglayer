/**
 * InspectorPanel 布局重构验收测试（layer-interaction-redesign 阶段 4）
 *
 * 追溯 spec: right-inspector-panel → "文件属性摘要" / "图层区完整交互" / "图层预设管理" / "移除独立统计视图"
 * - 未选中图层时属性区显示配置空态；选中时切换为配置表单
 * - 图层列表在下、属性区在上；列表可滚动
 * - 独立"预设"折叠区移除，预设出现在"添加图层"下拉
 * - "统计"占位折叠区移除
 */
import type React from 'react';
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { cleanup, render, screen, fireEvent, waitFor } from '@testing-library/react';
import { InspectorPanel } from './InspectorPanel';
import { LayerType } from '../types';
import type { LogLayer, LayerPreset } from '../types';
import { STORAGE_KEYS } from '../utils/storage';

vi.mock('../hooks/useLayerRegistry', () => ({
  useLayerRegistry: () => ({
    registry: {
      HIGHLIGHT: {
        type: 'HIGHLIGHT',
        display_name: '高亮',
        description: '',
        icon: 'highlight',
        is_builtin: true,
        ui_schema: [
          { name: 'query', type: 'search', display_name: '匹配文本' },
          { name: 'color', type: 'color', display_name: '图层颜色' },
        ],
      },
      JSON_FIELD: {
        type: 'JSON_FIELD',
        display_name: 'JSON Lines 字段过滤',
        description: '',
        icon: 'json',
        is_builtin: true,
        ui_schema: [
          { name: 'field', type: 'str', display_name: '字段路径', value: '' },
          {
            name: 'operator',
            type: 'dropdown',
            display_name: '运算符',
            value: 'equals',
            options: [
              { label: '等于', value: 'equals' },
              { label: '存在', value: 'exists' },
            ],
          },
          { name: 'value', type: 'str', display_name: '匹配值', value: '' },
          { name: 'ignoreCase', type: 'bool', display_name: '忽略大小写', value: false },
        ],
      },
      JSON_FIELD_HIGHLIGHT: {
        type: 'JSON_FIELD_HIGHLIGHT',
        display_name: 'JSON Lines 字段高亮',
        description: '',
        icon: 'json',
        is_builtin: true,
        ui_schema: [
          { name: 'field', type: 'str', display_name: '字段路径', value: '' },
          {
            name: 'operator',
            type: 'dropdown',
            display_name: '运算符',
            value: 'equals',
            options: [
              { label: '等于', value: 'equals' },
              { label: '存在', value: 'exists' },
            ],
          },
          { name: 'value', type: 'str', display_name: '匹配值', value: '' },
        ],
      },
    },
    loading: false,
    refresh: vi.fn(),
  }),
}));

const activeFile = {
  id: 'f1',
  name: 'app.log',
  path: '/logs/app.log',
  size: 1024,
  lineCount: 100,
  rawCount: 100,
  layers: [],
  isBridged: true,
};

const makeLayer = (overrides: Partial<LogLayer> = {}): LogLayer => ({
  id: 'l1',
  name: '高亮层',
  type: LayerType.HIGHLIGHT,
  enabled: true,
  isCollapsed: false,
  config: { query: 'ERROR', color: '#ef4444' },
  ...overrides,
});

interface PanelHarness {
  onLayerUpdate: ReturnType<typeof vi.fn>;
  onLayerToggle: ReturnType<typeof vi.fn>;
  onAddLayer: ReturnType<typeof vi.fn>;
  onPresetApply: ReturnType<typeof vi.fn>;
  onSavePresetWithName: ReturnType<typeof vi.fn>;
  setSelectedLayerId: ReturnType<typeof vi.fn>;
}

const renderPanel = (opts: {
  layers?: LogLayer[];
  selectedLayerId?: string | null;
  presets?: LayerPreset[];
  activeFile?: typeof activeFile & {
    jsonLines?: boolean;
    jsonFieldPaths?: string[];
    jsonFieldValues?: Record<string, string[]>;
  };
  onAddLayer?: ReturnType<typeof vi.fn>;
}): PanelHarness => {
  const onLayerUpdate = vi.fn();
  const onLayerToggle = vi.fn();
  const onPresetApply = vi.fn();
  const onSavePresetWithName = vi.fn();
  const onAddLayer = opts.onAddLayer ?? vi.fn();
  const setSelectedLayerId = vi.fn();
  const view = render(
    <InspectorPanel
      activeFile={opts.activeFile ?? activeFile}
      layers={opts.layers ?? []}
      selectedLayerId={opts.selectedLayerId ?? null}
      setSelectedLayerId={setSelectedLayerId}
      layerStats={{}}
      onLayerRemove={vi.fn()}
      onLayerToggle={onLayerToggle}
      onLayerUpdate={onLayerUpdate}
      onLayerDrop={vi.fn()}
      onAddLayer={onAddLayer}
      onJumpToLine={vi.fn()}
      canUndo={false}
      canRedo={false}
      onUndo={vi.fn()}
      onRedo={vi.fn()}
      presets={opts.presets ?? []}
      onPresetApply={onPresetApply}
      onPresetDelete={vi.fn()}
      onSavePresetWithName={onSavePresetWithName}
      saveStatus="idle"
      bookmarks={{}}
      bookmarkPreviews={{}}
      onToggleBookmark={vi.fn()}
      onClearBookmarks={vi.fn()}
      onJumpToBookmark={vi.fn()}
    />,
  );
  return {
    onLayerUpdate,
    onLayerToggle,
    onAddLayer,
    onPresetApply,
    onSavePresetWithName,
    setSelectedLayerId,
    unmount: view.unmount,
  };
};

describe('InspectorPanel 属性区（文件栏 / 图层配置 / 图层区完整交互）', () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it('未选中图层时显示紧凑文件栏与配置空态，不显示级别统计', () => {
    renderPanel({});
    expect(screen.getByTestId('inspector-file-header')).toBeTruthy();
    expect(screen.getByText('app.log')).toBeTruthy();
    expect(screen.getByText('/logs/app.log')).toBeTruthy();
    expect(screen.getByTestId('inspector-config-empty')).toBeTruthy();
    expect(screen.queryByTestId('summary-stats')).toBeNull();
    expect(screen.queryByTestId('summary-skeleton')).toBeNull();
  });

  it('JSON Lines 文件点击字段生成预填 JSON_FIELD 图层', () => {
    const onAddLayer = vi.fn();
    renderPanel({
      activeFile: {
        ...activeFile,
        jsonLines: true,
        jsonFieldPaths: ['level', 'user.name'],
      },
      onAddLayer,
    });

    fireEvent.click(screen.getByRole('button', { name: '按字段 user.name 过滤' }));
    expect(onAddLayer).toHaveBeenCalledWith(LayerType.JSON_FIELD, {
      field: 'user.name',
      operator: 'exists',
    });
  });

  it('JSON Lines 文件点击字段高亮按钮生成预填 JSON_FIELD_HIGHLIGHT 图层', () => {
    const onAddLayer = vi.fn();
    renderPanel({
      activeFile: {
        ...activeFile,
        jsonLines: true,
        jsonFieldPaths: ['level', 'user.name'],
      },
      onAddLayer,
    });

    fireEvent.click(screen.getByRole('button', { name: '按字段 user.name 高亮' }));
    expect(onAddLayer).toHaveBeenCalledWith(LayerType.JSON_FIELD_HIGHLIGHT, {
      field: 'user.name',
      operator: 'exists',
    });
  });

  it('展开 JSON 字段候选值并点击值生成 equals 过滤图层', () => {
    const onAddLayer = vi.fn();
    renderPanel({
      activeFile: {
        ...activeFile,
        jsonLines: true,
        jsonFieldPaths: ['level'],
        jsonFieldValues: { level: ['ERROR', 'INFO'] },
      },
      onAddLayer,
    });

    fireEvent.click(screen.getByRole('button', { name: '显示字段 level 的候选值' }));
    fireEvent.click(screen.getByRole('button', { name: '按字段 level 等于 ERROR 过滤' }));
    expect(onAddLayer).toHaveBeenCalledWith(LayerType.JSON_FIELD, {
      field: 'level',
      operator: 'equals',
      value: 'ERROR',
    });
  });

  it('纯文本文件不显示 JSON 字段入口', () => {
    renderPanel({
      activeFile: { ...activeFile, jsonLines: false, jsonFieldPaths: [] },
    });
    expect(screen.queryByTestId('json-fields-section')).toBeNull();
  });

  it('选中非法配置图层时配置区显示配置提示面板，合法配置不显示', async () => {
    renderPanel({
      layers: [
        makeLayer({
          id: 'bad',
          name: '非法高亮',
          config: { query: '[', regex: true, color: '#ef4444' },
        }),
      ],
      selectedLayerId: 'bad',
    });
    expect(screen.getByTestId('layer-config-issues').textContent).toContain('正则表达式无效');

    cleanup();
    renderPanel({
      layers: [makeLayer({ id: 'good', name: '合法高亮', config: { query: 'ERROR' } })],
      selectedLayerId: 'good',
    });
    expect(screen.queryByTestId('layer-config-issues')).toBeNull();
  });

  it('选中图层时属性区显示配置表单（搜索输入框出现），文件栏保持可见', async () => {
    renderPanel({ layers: [makeLayer()], selectedLayerId: 'l1' });
    await waitFor(() => {
      expect(screen.getByPlaceholderText('匹配文本')).toBeTruthy();
    });
    expect(screen.getByText('/logs/app.log')).toBeTruthy();
    expect(screen.queryByTestId('inspector-config-empty')).toBeNull();
  });

  it('恢复的图层缺少 config 时配置表单回退为空对象，不崩溃', async () => {
    const layerWithoutConfig = makeLayer({
      config: undefined as unknown as LogLayer['config'],
    });
    renderPanel({ layers: [layerWithoutConfig], selectedLayerId: 'l1' });
    await waitFor(() => {
      expect(screen.getByPlaceholderText('匹配文本')).toBeTruthy();
    });
  });

  it('未选中图层时属性区不显示配置表单', async () => {
    renderPanel({ layers: [makeLayer()], selectedLayerId: null });
    await waitFor(() => {
      expect(screen.queryByPlaceholderText('匹配文本')).toBeNull();
    });
  });

  it('点击图层列表空白处取消选中', async () => {
    const setSelectedLayerId = vi.fn();
    render(
      <InspectorPanel
        activeFile={activeFile}
        layers={[makeLayer()]}
        selectedLayerId="l1"
        setSelectedLayerId={setSelectedLayerId}
        layerStats={{}}
        onLayerRemove={vi.fn()}
        onLayerToggle={vi.fn()}
        onLayerUpdate={vi.fn()}
        onLayerDrop={vi.fn()}
        onAddLayer={vi.fn()}
        onJumpToLine={vi.fn()}
        canUndo={false}
        canRedo={false}
        onUndo={vi.fn()}
        onRedo={vi.fn()}
        presets={[]}
        onPresetApply={vi.fn()}
        onPresetDelete={vi.fn()}
        onSavePresetWithName={vi.fn()}
        saveStatus="idle"
        bookmarks={{}}
        bookmarkPreviews={{}}
        onToggleBookmark={vi.fn()}
        onClearBookmarks={vi.fn()}
        onJumpToBookmark={vi.fn()}
      />,
    );
    await waitFor(() => {
      expect(screen.getByPlaceholderText('匹配文本')).toBeTruthy();
    });

    // 图层列表区空白点击（标题栏"图层"折叠头区域之外的列表空白）
    const listArea = document.querySelector('.flex.flex-col.select-none');
    expect(listArea).toBeTruthy();
    fireEvent.click(listArea!);
    expect(setSelectedLayerId).toHaveBeenCalledWith(null);
  });

  it('属性区关闭按钮取消选中，恢复配置空态', async () => {
    const setSelectedLayerId = vi.fn();
    render(
      <InspectorPanel
        activeFile={activeFile}
        layers={[makeLayer()]}
        selectedLayerId="l1"
        setSelectedLayerId={setSelectedLayerId}
        layerStats={{}}
        onLayerRemove={vi.fn()}
        onLayerToggle={vi.fn()}
        onLayerUpdate={vi.fn()}
        onLayerDrop={vi.fn()}
        onAddLayer={vi.fn()}
        onJumpToLine={vi.fn()}
        canUndo={false}
        canRedo={false}
        onUndo={vi.fn()}
        onRedo={vi.fn()}
        presets={[]}
        onPresetApply={vi.fn()}
        onPresetDelete={vi.fn()}
        onSavePresetWithName={vi.fn()}
        saveStatus="idle"
        bookmarks={{}}
        bookmarkPreviews={{}}
        onToggleBookmark={vi.fn()}
        onClearBookmarks={vi.fn()}
        onJumpToBookmark={vi.fn()}
      />,
    );
    await waitFor(() => {
      expect(screen.getByPlaceholderText('匹配文本')).toBeTruthy();
    });

    fireEvent.click(screen.getByTitle('关闭配置'));
    expect(setSelectedLayerId).toHaveBeenCalledWith(null);
  });

  it('在操作台内按 Escape 取消选中', async () => {
    const setSelectedLayerId = vi.fn();
    render(
      <InspectorPanel
        activeFile={activeFile}
        layers={[makeLayer()]}
        selectedLayerId="l1"
        setSelectedLayerId={setSelectedLayerId}
        layerStats={{}}
        onLayerRemove={vi.fn()}
        onLayerToggle={vi.fn()}
        onLayerUpdate={vi.fn()}
        onLayerDrop={vi.fn()}
        onAddLayer={vi.fn()}
        onJumpToLine={vi.fn()}
        canUndo={false}
        canRedo={false}
        onUndo={vi.fn()}
        onRedo={vi.fn()}
        presets={[]}
        onPresetApply={vi.fn()}
        onPresetDelete={vi.fn()}
        onSavePresetWithName={vi.fn()}
        saveStatus="idle"
        bookmarks={{}}
        bookmarkPreviews={{}}
        onToggleBookmark={vi.fn()}
        onClearBookmarks={vi.fn()}
        onJumpToBookmark={vi.fn()}
      />,
    );
    await waitFor(() => {
      expect(screen.getByPlaceholderText('匹配文本')).toBeTruthy();
    });
    fireEvent.keyDown(screen.getByTestId('inspector-config-pane'), { key: 'Escape' });
    expect(setSelectedLayerId).toHaveBeenCalledWith(null);
  });

  it('未选中图层时按 Escape 不触发取消选中回调', () => {
    const { setSelectedLayerId } = renderPanel({});
    fireEvent.keyDown(screen.getByTestId('inspector-config-pane'), { key: 'Escape' });
    expect(setSelectedLayerId).not.toHaveBeenCalled();
  });
});

describe('InspectorPanel 预设与统计区（图层预设管理 / 移除独立统计视图）', () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it('不存在独立的"统计"折叠区', () => {
    renderPanel({});
    expect(screen.queryByText(/统计信息（第二版迭代）/)).toBeNull();
    expect(screen.queryByRole('heading', { name: /统计/ })).toBeNull();
  });

  it('不存在独立的"预设"折叠区', () => {
    renderPanel({ presets: [{ id: 'p1', name: '我的预设', layers: [makeLayer()] }] });
    expect(screen.queryByText('我的预设')).toBeNull();
    expect(screen.queryByText(/暂无预设/)).toBeNull();
  });

  it('预设出现在"添加图层"下拉中', async () => {
    const { onPresetApply } = renderPanel({
      presets: [{ id: 'p1', name: '我的预设', layers: [makeLayer()] }],
    });

    fireEvent.click(screen.getByTitle('添加图层'));
    expect(await screen.findByText('我的预设')).toBeTruthy();

    fireEvent.click(screen.getByText('我的预设'));
    expect(onPresetApply).toHaveBeenCalledWith(expect.objectContaining({ name: '我的预设' }));
  });
});

describe('InspectorPanel 菜单与折叠区状态', () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it('默认图层区展开，点击标题折叠/恢复', () => {
    renderPanel({});

    expect(screen.getByTitle('添加图层')).toBeTruthy();
    fireEvent.click(screen.getAllByText('图层')[0]);
    expect(screen.queryByTitle('添加图层')).toBeNull();

    fireEvent.click(screen.getAllByText('图层')[0]);
    expect(screen.getByTitle('添加图层')).toBeTruthy();
  });

  it('添加图层与新建分组按钮通过 click 触发（支持键盘激活）', async () => {
    const { onAddLayer } = renderPanel({});

    const addButton = screen.getByTitle('添加图层') as HTMLButtonElement;
    expect(addButton.type).toBe('button');
    fireEvent.click(addButton);
    expect(await screen.findByText('核心图层')).toBeTruthy();

    const folderButton = screen.getByTitle('新建分组') as HTMLButtonElement;
    expect(folderButton.type).toBe('button');
    fireEvent.click(folderButton);
    expect(onAddLayer).toHaveBeenCalledWith(LayerType.FOLDER);
  });

  it('添加图层菜单点击外部关闭', async () => {
    renderPanel({});

    fireEvent.click(screen.getByTitle('添加图层'));
    expect(screen.getByText('核心图层')).toBeTruthy();

    fireEvent.mouseDown(document.body);
    await waitFor(() => expect(screen.queryByText('核心图层')).toBeNull());
  });

  it('添加图层触发按钮声明菜单语义并同步展开状态', async () => {
    renderPanel({});

    const trigger = screen.getByTitle('添加图层') as HTMLButtonElement;
    expect(trigger.getAttribute('aria-haspopup')).toBe('menu');
    expect(trigger.getAttribute('aria-expanded')).toBe('false');

    fireEvent.click(trigger);
    await screen.findByRole('menu', { name: '添加图层' });
    expect(trigger.getAttribute('aria-expanded')).toBe('true');

    fireEvent.keyDown(window, { key: 'Escape' });
    await waitFor(() => expect(trigger.getAttribute('aria-expanded')).toBe('false'));
  });

  it('保存预设浮层确认后回调并关闭', () => {
    const { onSavePresetWithName } = renderPanel({});

    fireEvent.click(screen.getByTitle('保存为预设'));
    fireEvent.change(screen.getByPlaceholderText('输入预设名称...'), {
      target: { value: '排错预设' },
    });
    fireEvent.click(screen.getByText('确认'));

    expect(onSavePresetWithName).toHaveBeenCalledWith('排错预设');
    expect(screen.queryByPlaceholderText('输入预设名称...')).toBeNull();
  });
});

describe('InspectorPanel JSON Lines 警告与配置区高度', () => {
  const jsonLayer = (type: LayerType = LayerType.JSON_FIELD): LogLayer =>
    makeLayer({
      id: 'j1',
      name: 'JSON Lines 过滤',
      type,
      config: { field: 'name', operator: 'equals', value: 'loglayer' },
    });

  beforeEach(() => {
    vi.clearAllMocks();
    localStorage.removeItem(STORAGE_KEYS.inspectorConfigHeight);
  });

  afterEach(() => {
    cleanup();
    localStorage.removeItem(STORAGE_KEYS.inspectorConfigHeight);
  });

  it('非 JSON Lines 文件选中 JSON 字段过滤/高亮图层显示格式警告与转换示例', () => {
    for (const type of [LayerType.JSON_FIELD, LayerType.JSON_FIELD_HIGHLIGHT]) {
      renderPanel({
        activeFile: { ...activeFile, jsonLines: false },
        layers: [jsonLayer(type)],
        selectedLayerId: 'j1',
      });
      const warning = screen.getByTestId('json-lines-format-warning');
      expect(warning.textContent).toContain('当前文件不是 JSON Lines 格式');
      expect(warning.textContent).toContain('多行格式化 JSON');
      expect(warning.textContent).toContain('jq -c . input.json > output.jsonl');
      cleanup();
    }
  });

  it('纯文本（缺少 jsonLines 元数据）也显示警告', () => {
    renderPanel({
      activeFile,
      layers: [jsonLayer()],
      selectedLayerId: 'j1',
    });
    expect(screen.getByTestId('json-lines-format-warning')).toBeTruthy();
  });

  it('JSON Lines 文件不显示格式警告', () => {
    renderPanel({
      activeFile: { ...activeFile, jsonLines: true },
      layers: [jsonLayer(LayerType.JSON_FIELD_HIGHLIGHT)],
      selectedLayerId: 'j1',
    });
    expect(screen.queryByTestId('json-lines-format-warning')).toBeNull();
  });

  it('配置区分隔条具备 separator 语义，键盘调整高度并持久化', () => {
    renderPanel({ layers: [jsonLayer()], selectedLayerId: 'j1' });
    const separator = screen.getByRole('separator', { name: '调整图层配置区高度' });
    expect(separator.getAttribute('aria-orientation')).toBe('horizontal');
    expect(separator.getAttribute('aria-valuenow')).toBe('320');
    expect(separator.getAttribute('aria-valuemin')).toBe('160');
    expect(separator.getAttribute('aria-valuemax')).toBe('640');

    fireEvent.keyDown(separator, { key: 'ArrowDown' });
    expect(separator.getAttribute('aria-valuenow')).toBe('336');
    expect(JSON.parse(localStorage.getItem(STORAGE_KEYS.inspectorConfigHeight) ?? 'null')).toBe(
      336,
    );

    fireEvent.keyDown(separator, { key: 'ArrowUp' });
    expect(separator.getAttribute('aria-valuenow')).toBe('320');
  });

  it('高度 clamp 在最小/最大值范围内', () => {
    renderPanel({ layers: [jsonLayer()], selectedLayerId: 'j1' });
    const separator = screen.getByRole('separator', { name: '调整图层配置区高度' });
    for (let i = 0; i < 30; i++) fireEvent.keyDown(separator, { key: 'ArrowUp' });
    expect(separator.getAttribute('aria-valuenow')).toBe('160');
    for (let i = 0; i < 80; i++) fireEvent.keyDown(separator, { key: 'ArrowDown' });
    expect(separator.getAttribute('aria-valuenow')).toBe('640');
  });

  it('拖拽调整配置区高度过程中卸载移除 document 监听', () => {
    const removeSpy = vi.spyOn(document, 'removeEventListener');
    try {
      const { unmount } = renderPanel({ layers: [jsonLayer()], selectedLayerId: 'j1' });
      const separator = screen.getByRole('separator', { name: '调整图层配置区高度' });
      fireEvent.mouseDown(separator, { clientY: 100 });
      fireEvent.mouseMove(document, { clientY: 140 });

      removeSpy.mockClear();
      unmount();
      expect(removeSpy.mock.calls.some(([type]) => type === 'mousemove')).toBe(true);
      expect(removeSpy.mock.calls.some(([type]) => type === 'mouseup')).toBe(true);
    } finally {
      removeSpy.mockRestore();
    }
  });

  it('鼠标拖拽调整高度，双击复位', () => {
    renderPanel({ layers: [jsonLayer()], selectedLayerId: 'j1' });
    const separator = screen.getByRole('separator', { name: '调整图层配置区高度' });

    fireEvent.mouseDown(separator, { clientY: 100 });
    fireEvent.mouseMove(document, { clientY: 160 });
    fireEvent.mouseUp(document);
    expect(separator.getAttribute('aria-valuenow')).toBe('380');

    fireEvent.doubleClick(separator);
    expect(separator.getAttribute('aria-valuenow')).toBe('320');
  });

  it('切换选中图层/取消选中不改变配置区高度', () => {
    const layerA = jsonLayer();
    const layerB = makeLayer({ id: 'h1', name: '高亮层' });
    const { rerender } = render(
      <InspectorPanelShell
        layers={[layerA, layerB]}
        selectedLayerId="j1"
        activeFile={{ ...activeFile, jsonLines: true }}
      />,
    );
    const separator = screen.getByRole('separator', { name: '调整图层配置区高度' });
    fireEvent.keyDown(separator, { key: 'ArrowDown' });
    expect(separator.getAttribute('aria-valuenow')).toBe('336');

    rerender(
      <InspectorPanelShell
        layers={[layerA, layerB]}
        selectedLayerId="h1"
        activeFile={{ ...activeFile, jsonLines: true }}
      />,
    );
    expect(
      screen.getByRole('separator', { name: '调整图层配置区高度' }).getAttribute('aria-valuenow'),
    ).toBe('336');

    rerender(
      <InspectorPanelShell
        layers={[layerA, layerB]}
        selectedLayerId={null}
        activeFile={{ ...activeFile, jsonLines: true }}
      />,
    );
    expect(
      screen.getByRole('separator', { name: '调整图层配置区高度' }).getAttribute('aria-valuenow'),
    ).toBe('336');
  });

  it.each([
    ['{not-json', '320'],
    ['"336"', '320'],
    ['null', '320'],
    ['true', '320'],
    ['9999', '640'],
    ['-5', '160'],
    ['{}', '320'],
  ])('存储的脏数据 %s 回退/收敛到合法高度 %s', (raw, expected) => {
    localStorage.setItem(STORAGE_KEYS.inspectorConfigHeight, raw);
    renderPanel({ layers: [jsonLayer()], selectedLayerId: 'j1' });
    const separator = screen.getByRole('separator', { name: '调整图层配置区高度' });
    expect(separator.getAttribute('aria-valuenow')).toBe(expected);
  });
});

const InspectorPanelShell: React.FC<{
  layers: LogLayer[];
  selectedLayerId: string | null;
  activeFile: typeof activeFile & { jsonLines?: boolean };
}> = ({ layers, selectedLayerId, activeFile: file }) => (
  <InspectorPanel
    activeFile={file}
    layers={layers}
    selectedLayerId={selectedLayerId}
    setSelectedLayerId={vi.fn()}
    layerStats={{}}
    onLayerRemove={vi.fn()}
    onLayerToggle={vi.fn()}
    onLayerUpdate={vi.fn()}
    onLayerDrop={vi.fn()}
    onAddLayer={vi.fn()}
    onJumpToLine={vi.fn()}
    canUndo={false}
    canRedo={false}
    onUndo={vi.fn()}
    onRedo={vi.fn()}
    presets={[]}
    onPresetApply={vi.fn()}
    onPresetDelete={vi.fn()}
    onSavePresetWithName={vi.fn()}
    saveStatus="idle"
    bookmarks={{}}
    bookmarkPreviews={{}}
    onToggleBookmark={vi.fn()}
    onClearBookmarks={vi.fn()}
    onJumpToBookmark={vi.fn()}
  />
);

describe('InspectorPanel 折叠箭头与 Escape 作用域', () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it('折叠箭头方向与展开状态一致', () => {
    renderPanel({});
    const arrowFor = (title: string) => {
      const header = screen.getAllByText(title)[0].parentElement as HTMLElement;
      return header.querySelector('svg') as SVGElement;
    };
    expect(arrowFor('图层').getAttribute('class')).toContain('rotate-90');

    fireEvent.click(screen.getAllByText('图层')[0]);
    expect(arrowFor('图层').getAttribute('class')).not.toContain('rotate-90');

    expect(arrowFor('书签').getAttribute('class')).not.toContain('rotate-90');

    fireEvent.click(screen.getByText('书签'));
    expect(arrowFor('书签').getAttribute('class')).toContain('rotate-90');
  });

  it('折叠分区标题支持键盘切换并暴露 aria-expanded 状态', () => {
    renderPanel({});

    const layers = screen.getByRole('button', { name: /^图层/ });
    expect(layers.getAttribute('aria-expanded')).toBe('true');
    expect(layers.tabIndex).toBe(0);
    layers.focus();
    fireEvent.keyDown(layers, { key: 'Enter' });
    const layersAfter = screen.getByRole('button', { name: /^图层/ });
    expect(layersAfter).toBe(layers);
    expect(document.activeElement).toBe(layersAfter);
    expect(layersAfter.getAttribute('aria-expanded')).toBe('false');
    expect(screen.queryByTitle('添加图层')).toBeNull();
    fireEvent.keyDown(layersAfter, { key: ' ' });
    expect(layersAfter.getAttribute('aria-expanded')).toBe('true');
    expect(screen.getByTitle('添加图层')).toBeTruthy();

    const bookmarks = screen.getByRole('button', { name: /^书签/ });
    expect(bookmarks.getAttribute('aria-expanded')).toBe('false');
    fireEvent.keyDown(bookmarks, { key: 'Enter' });
    expect(bookmarks.getAttribute('aria-expanded')).toBe('true');
    expect(screen.getByText(/暂无书签/)).toBeTruthy();
  });

  it('重命名输入框按 Escape 只取消编辑，不取消图层选中', async () => {
    const { setSelectedLayerId } = renderPanel({ layers: [makeLayer()], selectedLayerId: 'l1' });
    await waitFor(() => expect(screen.getByPlaceholderText('匹配文本')).toBeTruthy());

    fireEvent.doubleClick(screen.getByText('高亮层'));
    const input = screen.getByLabelText('重命名图层');
    fireEvent.keyDown(input, { key: 'Escape' });

    expect(screen.queryByLabelText('重命名图层')).toBeNull();
    expect(setSelectedLayerId).not.toHaveBeenCalled();
  });

  it('保存预设输入框按 Escape 只关闭浮层，不取消图层选中', async () => {
    const { setSelectedLayerId } = renderPanel({ layers: [makeLayer()], selectedLayerId: 'l1' });
    await waitFor(() => expect(screen.getByPlaceholderText('匹配文本')).toBeTruthy());

    fireEvent.click(screen.getByTitle('保存为预设'));
    const input = screen.getByPlaceholderText('输入预设名称...');
    fireEvent.keyDown(input, { key: 'Escape' });

    expect(screen.queryByPlaceholderText('输入预设名称...')).toBeNull();
    expect(setSelectedLayerId).not.toHaveBeenCalled();
  });

  it('配置表单输入框按 Escape 不取消选中', async () => {
    const { setSelectedLayerId } = renderPanel({ layers: [makeLayer()], selectedLayerId: 'l1' });
    await waitFor(() => expect(screen.getByPlaceholderText('匹配文本')).toBeTruthy());

    fireEvent.keyDown(screen.getByPlaceholderText('匹配文本'), { key: 'Escape' });
    expect(setSelectedLayerId).not.toHaveBeenCalled();
  });
});

describe('InspectorPanel JSON 字段入口去重', () => {
  const jsonFieldsFile = {
    ...activeFile,
    jsonLines: true,
    jsonFieldPaths: ['level', 'user.name'],
    jsonFieldValues: { level: ['ERROR', 'INFO'] },
  };
  const jsonFilter = (overrides: Partial<LogLayer> = {}): LogLayer =>
    makeLayer({
      id: 'j1',
      name: 'JSON Lines 过滤',
      type: LayerType.JSON_FIELD,
      config: { field: 'level', operator: 'exists' },
      ...overrides,
    });

  it('已存在等价 JSON_FIELD 图层时点击字段选中已有层，不新增重复层', () => {
    const harness = renderPanel({
      activeFile: jsonFieldsFile,
      layers: [jsonFilter()],
    });

    fireEvent.click(screen.getByRole('button', { name: '按字段 level 过滤' }));

    expect(harness.onAddLayer).not.toHaveBeenCalled();
    expect(harness.setSelectedLayerId).toHaveBeenCalledWith('j1');
    expect(harness.onLayerUpdate).not.toHaveBeenCalled();
  });

  it('已有层或父分组被禁用时点击字段会启用并选中', () => {
    const folder = makeLayer({
      id: 'folder-1',
      name: '分组',
      type: LayerType.FOLDER,
      enabled: false,
      config: {},
    });
    const existing = jsonFilter({ enabled: false, groupId: 'folder-1' });
    const harness = renderPanel({
      activeFile: jsonFieldsFile,
      layers: [folder, existing],
    });

    fireEvent.click(screen.getByRole('button', { name: '按字段 level 过滤' }));

    expect(harness.onAddLayer).not.toHaveBeenCalled();
    expect(harness.setSelectedLayerId).toHaveBeenCalledWith('j1');
    expect(harness.onLayerUpdate).toHaveBeenCalledWith('j1', { enabled: true });
    expect(harness.onLayerUpdate).toHaveBeenCalledWith('folder-1', { enabled: true });
  });

  it('不同字段仍正常创建新图层', () => {
    const harness = renderPanel({
      activeFile: jsonFieldsFile,
      layers: [jsonFilter()],
    });

    fireEvent.click(screen.getByRole('button', { name: '按字段 user.name 过滤' }));

    expect(harness.onAddLayer).toHaveBeenCalledWith(LayerType.JSON_FIELD, {
      field: 'user.name',
      operator: 'exists',
    });
    expect(harness.setSelectedLayerId).not.toHaveBeenCalledWith('j1');
  });

  it('候选值 equals 命中已有等价层时去重选中', () => {
    const existing = jsonFilter({
      id: 'j-eq',
      config: { field: 'level', operator: 'equals', value: 'ERROR' },
    });
    const harness = renderPanel({
      activeFile: jsonFieldsFile,
      layers: [existing],
    });

    fireEvent.click(screen.getByRole('button', { name: '显示字段 level 的候选值' }));
    fireEvent.click(screen.getByRole('button', { name: '按字段 level 等于 ERROR 过滤' }));

    expect(harness.onAddLayer).not.toHaveBeenCalled();
    expect(harness.setSelectedLayerId).toHaveBeenCalledWith('j-eq');
  });
});
