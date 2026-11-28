/**
 * dockview 面板操作纯函数：供标签页菜单、顶部栏和命令面板共用。
 */

import type { DockviewApi, GetTabContextMenuItemsParams, IDockviewPanel } from 'dockview-react';

export type SplitDirection = 'right' | 'below';

export interface TabContextMenuItem {
  label: string;
  action: () => void;
  disabled?: boolean;
}

let splitSequence = 0;

export function createSplitPanelId(panelId: string): string {
  splitSequence += 1;
  return `${panelId}__split__${Date.now().toString(36)}__${splitSequence}`;
}

export function splitPanel(
  api: DockviewApi | null | undefined,
  panel: IDockviewPanel | null | undefined,
  direction: SplitDirection,
): IDockviewPanel | null {
  if (!api || !panel) return null;

  return api.addPanel({
    id: createSplitPanelId(panel.id),
    component: 'logViewer',
    title: panel.title,
    params: panel.params,
    position: { referencePanel: panel, direction },
  });
}

export function splitActivePanel(
  api: DockviewApi | null | undefined,
  direction: SplitDirection,
): IDockviewPanel | null {
  return splitPanel(api, api?.activePanel, direction);
}

export function closeActivePanel(api: DockviewApi | null | undefined): boolean {
  const panel = api?.activePanel;
  if (!panel) return false;
  panel.api.close();
  return true;
}

/** 构建标签页右键菜单；复制路径回调由调用方注入，便于测试与复用。 */
export function buildTabContextMenuItems(
  params: GetTabContextMenuItemsParams,
  copyPath?: (path: string) => void,
): (TabContextMenuItem | 'separator')[] {
  const { panel, group, api } = params;
  const uri = panel.params?.uri as string | undefined;

  return [
    { label: '向右分屏', action: () => splitPanel(api, panel, 'right') },
    { label: '向下分屏', action: () => splitPanel(api, panel, 'below') },
    {
      label: '复制文件路径',
      disabled: !uri,
      action: () => {
        if (uri) copyPath?.(uri);
      },
    },
    'separator',
    { label: '关闭', action: () => panel.api.close() },
    {
      label: '关闭其他',
      action: () => {
        group.panels.filter((item) => item.id !== panel.id).forEach((item) => item.api.close());
      },
    },
    {
      label: '关闭全部',
      action: () => {
        [...api.panels].forEach((item) => item.api.close());
      },
    },
  ];
}
