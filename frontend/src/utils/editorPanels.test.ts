import { describe, expect, it, vi } from 'vitest';
import { buildTabContextMenuItems, closeActivePanel, splitPanel } from './editorPanels';

function createApi() {
  const activePanel = {
    id: 'log-view-file',
    title: 'app.log',
    params: { fileId: 'f1', uri: '/tmp/app.log' },
    api: { close: vi.fn() },
  };
  const addPanel = vi.fn((options: unknown) => options);
  return {
    activePanel,
    addPanel,
    panels: [activePanel],
  };
}

describe('editorPanels', () => {
  it('向右分屏时复制当前面板参数并使用唯一 id', () => {
    const api = createApi() as any;
    const first = splitPanel(api, api.activePanel, 'right') as any;
    const second = splitPanel(api, api.activePanel, 'right') as any;

    expect(api.addPanel).toHaveBeenCalledTimes(2);
    expect(api.addPanel.mock.calls[0][0]).toMatchObject({
      component: 'logViewer',
      title: 'app.log',
      params: { fileId: 'f1', uri: '/tmp/app.log' },
      position: { referencePanel: api.activePanel, direction: 'right' },
    });
    expect(first.id).not.toBe(second.id);
    expect(first.id.startsWith('log-view-file__split__')).toBe(true);
  });

  it('向下分屏使用 below 方向', () => {
    const api = createApi() as any;
    splitPanel(api, api.activePanel, 'below');
    expect(api.addPanel.mock.calls[0][0].position.direction).toBe('below');
  });

  it('关闭当前面板调用面板 API，无激活面板时返回 false', () => {
    const api = createApi() as any;
    expect(closeActivePanel(api)).toBe(true);
    expect(api.activePanel.api.close).toHaveBeenCalled();
    expect(closeActivePanel({ ...api, activePanel: undefined } as any)).toBe(false);
  });

  it('构建中文标签页菜单并复制文件路径', () => {
    const api = createApi() as any;
    const copyPath = vi.fn();
    const items = buildTabContextMenuItems(
      { panel: api.activePanel, group: { panels: api.panels }, api, event: {} } as any,
      copyPath,
    );

    const labels = items
      .filter((item): item is Exclude<typeof item, 'separator'> => item !== 'separator')
      .map((item) => item.label);
    expect(labels).toEqual([
      '向右分屏',
      '向下分屏',
      '复制文件路径',
      '关闭',
      '关闭其他',
      '关闭全部',
    ]);
    expect(items[3]).toBe('separator');

    const splitRight = items[0] as { action: () => void };
    splitRight.action();
    expect(api.addPanel.mock.calls[0][0].position.direction).toBe('right');

    const copyItem = items[2] as { action: () => void };
    copyItem.action();
    expect(copyPath).toHaveBeenCalledWith('/tmp/app.log');
  });

  it('没有文件路径时禁用复制文件路径菜单项', () => {
    const api = createApi() as any;
    const items = buildTabContextMenuItems({
      panel: { ...api.activePanel, params: {} },
      group: { panels: api.panels },
      api,
      event: {},
    } as any);

    expect((items[2] as { disabled?: boolean }).disabled).toBe(true);
  });
});
