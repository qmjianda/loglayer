/**
 * useCommands - 命令面板命令定义与全局快捷键监听。
 *
 * 展示文案统一从 shortcuts 注册表格式化；实际行为通过依赖注入，
 * 避免 App.tsx 继续膨胀。
 */
import { useEffect } from 'react';
import { Command } from '../components/CommandPalette';
import { useSearchStore } from '../store/searchStore';
import { LayerType } from '../types';
import { getRecentColors, RECOMMENDED_COLORS } from '../constants/colors';
import { formatShortcut, matchesShortcut } from '../constants/shortcuts';
import { isEditableEventTarget } from '../utils/keyboard';
import type { FileData } from './useFileManagement';

type SplitDirection = 'right' | 'below';

interface UseCommandsDeps {
  handleOpenFolder: () => void;
  handleToggleWatch: () => void;
  findNextSearchMatchWithJump: (direction: 'next' | 'prev') => void;
  setIsGoToLineVisible: (v: boolean) => void;
  setActiveView: (v: 'main' | 'search' | 'workspace' | 'help') => void;
  setIsCommandPaletteVisible: (v: boolean) => void;
  setIsSettingsVisible: (v: boolean) => void;
  setIsShortcutsVisible: (v: boolean) => void;
  setIsDebugVisible: (v: boolean | ((prev: boolean) => boolean)) => void;
  addLayer: (type: LayerType, config: unknown) => void;
  activeFileId: string | null;
  activeFile: FileData | undefined;
  bookmarks: Record<string, Record<number, string>>;
  onSplitPanel: (direction: SplitDirection) => void;
  onClosePanel: () => void;
  onCopyActiveFilePath: () => void;
  onToggleSidebar: () => void;
  onToggleInspector: () => void;
  onZoomIn: () => void;
  onZoomOut: () => void;
  onResetZoom: () => void;
  onToggleTheme: () => void;
  canReopenClosed: boolean;
  onReopenClosed: () => void;
  onExportVisible: (format: 'txt' | 'json' | 'csv') => void;
  onCollapseAllHiddenRuns: () => void;
}

export const useCommands = ({
  handleOpenFolder,
  handleToggleWatch,
  findNextSearchMatchWithJump,
  setIsGoToLineVisible,
  setActiveView,
  setIsCommandPaletteVisible,
  setIsSettingsVisible,
  setIsShortcutsVisible,
  setIsDebugVisible,
  addLayer,
  activeFileId,
  activeFile,
  bookmarks,
  onSplitPanel,
  onClosePanel,
  onCopyActiveFilePath,
  onToggleSidebar,
  onToggleInspector,
  onZoomIn,
  onZoomOut,
  onResetZoom,
  onToggleTheme,
  canReopenClosed,
  onReopenClosed,
  onExportVisible,
  onCollapseAllHiddenRuns,
}: UseCommandsDeps) => {
  const commands: Command[] = [
    {
      id: 'file.open',
      label: '打开文件或文件夹',
      shortcut: formatShortcut('Mod+O'),
      category: '文件',
      action: handleOpenFolder,
    },
    {
      id: 'file.exportTxt',
      label: '导出当前视图 (TXT)',
      category: '文件',
      action: () => onExportVisible('txt'),
      enabled: Boolean(activeFileId),
    },
    {
      id: 'file.exportJson',
      label: '导出当前视图 (JSON)',
      category: '文件',
      action: () => onExportVisible('json'),
      enabled: Boolean(activeFileId),
    },
    {
      id: 'file.exportCsv',
      label: '导出当前视图 (CSV)',
      category: '文件',
      action: () => onExportVisible('csv'),
      enabled: Boolean(activeFileId),
    },
    {
      id: 'panel.reopenClosed',
      label: '重新打开关闭的标签',
      shortcut: formatShortcut('Mod+Alt+T'),
      category: '面板',
      action: onReopenClosed,
      enabled: canReopenClosed,
    },
    {
      id: 'file.copyPath',
      label: '复制文件路径',
      category: '文件',
      action: onCopyActiveFilePath,
      enabled: Boolean(activeFile?.path),
    },
    {
      id: 'panel.splitRight',
      label: '向右分屏',
      shortcut: formatShortcut('Mod+\\'),
      category: '面板',
      action: () => onSplitPanel('right'),
      enabled: Boolean(activeFileId),
    },
    {
      id: 'panel.splitDown',
      label: '向下分屏',
      shortcut: formatShortcut('Mod+Shift+\\'),
      category: '面板',
      action: () => onSplitPanel('below'),
      enabled: Boolean(activeFileId),
    },
    {
      id: 'panel.close',
      label: '关闭当前面板',
      shortcut: formatShortcut('Alt+W'),
      category: '面板',
      action: onClosePanel,
      enabled: Boolean(activeFileId),
    },
    {
      id: 'view.collapseAll',
      label: '全部折叠隐藏段',
      shortcut: formatShortcut('Mod+Alt+['),
      category: '面板',
      action: onCollapseAllHiddenRuns,
      enabled: Boolean(activeFileId) && (activeFile?.expandedRunCount ?? 0) > 0,
    },
    {
      id: 'view.toggleSidebar',
      label: '切换左侧边栏',
      shortcut: formatShortcut('Mod+B'),
      category: '视图',
      action: onToggleSidebar,
    },
    {
      id: 'view.toggleInspector',
      label: '切换右侧检视面板',
      shortcut: formatShortcut('Mod+J'),
      category: '视图',
      action: onToggleInspector,
    },
    {
      id: 'view.zoomIn',
      label: '放大日志字体',
      shortcut: formatShortcut('Mod+='),
      category: '视图',
      action: onZoomIn,
    },
    {
      id: 'view.zoomOut',
      label: '缩小日志字体',
      shortcut: formatShortcut('Mod+-'),
      category: '视图',
      action: onZoomOut,
    },
    {
      id: 'view.zoomReset',
      label: '重置日志字体大小',
      shortcut: formatShortcut('Mod+0'),
      category: '视图',
      action: onResetZoom,
    },
    {
      id: 'view.toggleTheme',
      label: '切换深浅主题',
      category: '视图',
      action: onToggleTheme,
    },
    {
      id: 'view.workspace',
      label: '工作区搜索',
      shortcut: formatShortcut('Mod+Shift+F'),
      category: '视图',
      action: () => setActiveView('workspace'),
    },
    {
      id: 'view.main',
      label: '主视图',
      category: '视图',
      action: () => setActiveView('main'),
    },
    {
      id: 'view.search',
      label: '搜索视图',
      category: '视图',
      action: () => setActiveView('search'),
    },
    {
      id: 'view.help',
      label: '帮助与 API',
      category: '视图',
      action: () => setActiveView('help'),
    },
    {
      id: 'search.focus',
      label: '聚焦当前面板查找框',
      shortcut: formatShortcut('Mod+F'),
      category: '搜索',
      action: () => {
        const panelId = useSearchStore.getState().activePanelId;
        if (panelId) useSearchStore.getState().requestFocus(panelId);
      },
    },
    {
      id: 'search.next',
      label: '下一个匹配',
      shortcut: formatShortcut('F3'),
      category: '搜索',
      action: () => findNextSearchMatchWithJump('next'),
    },
    {
      id: 'search.prev',
      label: '上一个匹配',
      shortcut: formatShortcut('Shift+F3'),
      category: '搜索',
      action: () => findNextSearchMatchWithJump('prev'),
    },
    {
      id: 'goto.line',
      label: '跳转到行',
      shortcut: formatShortcut('Mod+G'),
      category: '导航',
      action: () => setIsGoToLineVisible(true),
    },
    {
      id: 'layer.new',
      label: '新建高亮图层',
      category: '图层',
      action: () => {
        addLayer(LayerType.HIGHLIGHT, { query: '', color: '#fbbf24', enabled: true });
      },
    },
    {
      id: 'layer.highlightSelection',
      label: '高亮选中文本',
      shortcut: formatShortcut('Mod+Shift+H'),
      category: '图层',
      action: () => {
        const selectedText = window.getSelection()?.toString().trim() ?? '';
        if (!selectedText) return;
        const color = getRecentColors()[0] ?? RECOMMENDED_COLORS[0];
        addLayer(LayerType.HIGHLIGHT, { query: selectedText, color });
      },
    },
    {
      id: 'bookmark.export',
      label: '导出书签',
      category: '书签',
      action: () => {
        if (!activeFileId || !bookmarks[activeFileId]) return;
        const fileBookmarks = bookmarks[activeFileId];
        const exportData = {
          file: activeFile?.name,
          exportedAt: new Date().toISOString(),
          bookmarks: Object.entries(fileBookmarks).map(([line, comment]) => ({
            line: parseInt(line),
            comment,
          })),
        };
        const blob = new Blob([JSON.stringify(exportData, null, 2)], {
          type: 'application/json',
        });
        const url = URL.createObjectURL(blob);
        const a = document.createElement('a');
        a.href = url;
        a.download = `${activeFile?.name || 'bookmarks'}_bookmarks.json`;
        a.click();
        URL.revokeObjectURL(url);
      },
    },
    {
      id: 'help.shortcuts',
      label: '查看键盘快捷键',
      shortcut: formatShortcut('?'),
      category: '帮助',
      action: () => setIsShortcutsVisible(true),
    },
    {
      id: 'settings.open',
      label: '打开设置',
      shortcut: formatShortcut('Mod+,'),
      category: '设置',
      action: () => setIsSettingsVisible(true),
    },
  ];

  // 命令面板与全局快捷键监听
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      // F3/Shift+F3 搜索匹配导航：经 App 编排自动展开隐藏段并定位物理行（输入框聚焦时也生效）
      if (matchesShortcut(e, 'F3')) {
        e.preventDefault();
        findNextSearchMatchWithJump('next');
        return;
      }
      if (matchesShortcut(e, 'Shift+F3')) {
        e.preventDefault();
        findNextSearchMatchWithJump('prev');
        return;
      }

      const isInputTarget = isEditableEventTarget(e.target);
      // 命令面板是全局导航入口，输入框聚焦时也允许打开；
      // 其它快捷键（包括单键 ?）仍让位给文本输入。
      if (isInputTarget && !matchesShortcut(e, 'F1') && !matchesShortcut(e, 'Mod+Shift+P')) {
        return;
      }

      if (matchesShortcut(e, 'F1') || matchesShortcut(e, 'Mod+Shift+P')) {
        e.preventDefault();
        setIsCommandPaletteVisible(true);
        return;
      }

      if (matchesShortcut(e, 'Mod+Shift+F')) {
        e.preventDefault();
        setActiveView('workspace');
        return;
      }

      if (matchesShortcut(e, 'Mod+Alt+T')) {
        e.preventDefault();
        if (canReopenClosed) onReopenClosed();
        return;
      }

      if (e.key === '?' && !e.metaKey && !e.ctrlKey && !e.altKey) {
        e.preventDefault();
        setIsShortcutsVisible(true);
        return;
      }

      if (matchesShortcut(e, 'Mod+\\')) {
        e.preventDefault();
        onSplitPanel('right');
        return;
      }

      if (matchesShortcut(e, 'Mod+Shift+\\')) {
        e.preventDefault();
        onSplitPanel('below');
        return;
      }

      if (matchesShortcut(e, 'Alt+W')) {
        e.preventDefault();
        onClosePanel();
        return;
      }

      if (matchesShortcut(e, 'Mod+Alt+[')) {
        e.preventDefault();
        onCollapseAllHiddenRuns();
        return;
      }

      if (matchesShortcut(e, 'Mod+J')) {
        e.preventDefault();
        onToggleInspector();
        return;
      }

      if (matchesShortcut(e, 'Mod+=')) {
        e.preventDefault();
        onZoomIn();
        return;
      }

      if (matchesShortcut(e, 'Mod+-')) {
        e.preventDefault();
        onZoomOut();
        return;
      }

      if (matchesShortcut(e, 'Mod+0')) {
        e.preventDefault();
        onResetZoom();
        return;
      }

      // Ctrl/Cmd+Shift+H: 高亮选中文本
      if (matchesShortcut(e, 'Mod+Shift+H')) {
        e.preventDefault();
        const selectedText = window.getSelection()?.toString().trim() ?? '';
        if (selectedText) {
          const color = getRecentColors()[0] ?? RECOMMENDED_COLORS[0];
          addLayer(LayerType.HIGHLIGHT, { query: selectedText, color });
        }
        return;
      }

      // Ctrl/Cmd+Shift+T: 文件监视
      if (matchesShortcut(e, 'Mod+Shift+T')) {
        e.preventDefault();
        handleToggleWatch();
        return;
      }

      // Ctrl/Cmd+Shift+D: Debug overlay（诊断浮层）
      if (matchesShortcut(e, 'Mod+Shift+D')) {
        e.preventDefault();
        setIsDebugVisible((v) => !v);
        return;
      }

      // Ctrl/Cmd+,: 设置
      if (matchesShortcut(e, 'Mod+,')) {
        e.preventDefault();
        setIsSettingsVisible(true);
      }
    };

    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [
    handleToggleWatch,
    setIsSettingsVisible,
    setIsCommandPaletteVisible,
    setIsShortcutsVisible,
    setIsDebugVisible,
    addLayer,
    onSplitPanel,
    onClosePanel,
    onToggleInspector,
    onZoomIn,
    onZoomOut,
    onResetZoom,
    setActiveView,
    canReopenClosed,
    onReopenClosed,
    onCollapseAllHiddenRuns,
    findNextSearchMatchWithJump,
  ]);

  return commands;
};
