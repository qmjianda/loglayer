/**
 * 应用快捷键注册表。
 *
 * 展示文案与命令面板提示共用此定义；实际事件监听仍由各 hook 执行。
 * `Mod` 在 macOS 表示 Command，在其他平台表示 Ctrl。
 */

export interface ShortcutDefinition {
  id: string;
  keys: string;
  description: string;
  category: string;
}

export const SHORTCUT_CATEGORIES = [
  '文件',
  '导航',
  '搜索',
  '面板',
  '编辑',
  '命令与设置',
  '应用',
] as const;

export const SHORTCUTS: ShortcutDefinition[] = [
  { id: 'file.open', keys: 'Mod+O', description: '打开文件/文件夹选择器', category: '文件' },
  { id: 'file.openFolder', keys: 'Mod+Shift+O', description: '打开文件夹选择器', category: '文件' },

  { id: 'goto.line', keys: 'Mod+G', description: '跳转到行', category: '导航' },
  { id: 'bookmark.next', keys: 'F2', description: '下一个书签', category: '导航' },
  { id: 'bookmark.prev', keys: 'Shift+F2', description: '上一个书签', category: '导航' },
  { id: 'search.next', keys: 'F3', description: '下一个匹配', category: '导航' },
  { id: 'search.prev', keys: 'Shift+F3', description: '上一个匹配', category: '导航' },

  { id: 'search.find', keys: 'Mod+F', description: '打开或聚焦当前面板查找框', category: '搜索' },
  { id: 'search.workspace', keys: 'Mod+Shift+F', description: '工作区搜索', category: '搜索' },
  { id: 'search.case', keys: 'Alt+C', description: '查找框内切换大小写敏感', category: '搜索' },
  { id: 'search.wholeWord', keys: 'Alt+W', description: '查找框内切换全字匹配', category: '搜索' },
  { id: 'search.regex', keys: 'Alt+R', description: '查找框内切换正则表达式', category: '搜索' },

  { id: 'panel.splitRight', keys: 'Mod+\\', description: '向右分屏', category: '面板' },
  { id: 'panel.splitDown', keys: 'Mod+Shift+\\', description: '向下分屏', category: '面板' },
  { id: 'panel.close', keys: 'Alt+W', description: '关闭当前面板', category: '面板' },
  {
    id: 'view.collapseAll',
    keys: 'Mod+Alt+[',
    description: '全部折叠隐藏段',
    category: '面板',
  },
  {
    id: 'panel.reopenClosed',
    keys: 'Mod+Alt+T',
    description: '重新打开关闭的标签',
    category: '面板',
  },
  { id: 'view.sidebar', keys: 'Mod+B', description: '切换左侧边栏', category: '面板' },
  { id: 'view.inspector', keys: 'Mod+J', description: '切换右侧检视面板', category: '面板' },
  { id: 'view.zoomIn', keys: 'Mod+=', description: '放大日志字体', category: '面板' },
  { id: 'view.zoomOut', keys: 'Mod+-', description: '缩小日志字体', category: '面板' },
  { id: 'view.zoomReset', keys: 'Mod+0', description: '重置日志字体大小', category: '面板' },

  { id: 'edit.copy', keys: 'Mod+C', description: '复制选中内容', category: '编辑' },
  { id: 'edit.undo', keys: 'Mod+Z', description: '撤销图层操作', category: '编辑' },
  { id: 'edit.redo', keys: 'Mod+Shift+Z', description: '重做图层操作', category: '编辑' },

  {
    id: 'command.palette',
    keys: 'Mod+Shift+P',
    description: '打开命令面板',
    category: '命令与设置',
  },
  { id: 'command.shortcuts', keys: '?', description: '打开快捷键面板', category: '命令与设置' },
  { id: 'settings.open', keys: 'Mod+,', description: '打开设置', category: '命令与设置' },

  {
    id: 'watch.toggle',
    keys: 'Mod+Shift+T',
    description: '开始或停止文件监视',
    category: '应用',
  },
  {
    id: 'layer.highlightSelection',
    keys: 'Mod+Shift+H',
    description: '高亮选中的文本',
    category: '应用',
  },
  { id: 'debug.toggle', keys: 'Mod+Shift+D', description: '打开诊断浮层', category: '应用' },
];

export function shortcutById(id: string): ShortcutDefinition | undefined {
  return SHORTCUTS.find((shortcut) => shortcut.id === id);
}

export function isMacPlatform(): boolean {
  if (typeof navigator === 'undefined') return false;
  return /Mac|iPhone|iPad|iPod/i.test(navigator.platform || navigator.userAgent || '');
}

const MAC_MODIFIERS: Record<string, string> = {
  Mod: '⌘',
  Ctrl: '⌃',
  Alt: '⌥',
  Shift: 'Shift',
};

function displayPart(part: string, isMac: boolean): string {
  if (part === 'Mod') return isMac ? MAC_MODIFIERS.Mod : 'Ctrl';
  if (part === 'Ctrl') return isMac ? MAC_MODIFIERS.Ctrl : 'Ctrl';
  if (part === 'Alt') return isMac ? MAC_MODIFIERS.Alt : 'Alt';
  if (part === 'Shift') return isMac ? MAC_MODIFIERS.Shift : 'Shift';
  if (part.length === 1 && /[a-z]/i.test(part)) return part.toUpperCase();
  return part;
}

/** 将 `Mod+Shift+P` 格式化为当前平台的可读文案。 */
export function formatShortcut(keys: string, isMac: boolean = isMacPlatform()): string {
  return keys
    .split('+')
    .filter(Boolean)
    .map((part) => displayPart(part, isMac))
    .join(' + ');
}

function keyMatches(event: KeyboardEvent, key: string): boolean {
  const normalized = key.toLowerCase();
  if (normalized === '\\') {
    return event.key === '\\' || event.code === 'Backslash';
  }
  if (normalized === '=') {
    return event.key === '=' || event.key === '+';
  }
  if (normalized === '-') {
    return event.key === '-' || event.key === '_';
  }
  if (normalized === '[') {
    return event.key === '[' || event.code === 'BracketLeft';
  }
  if (normalized.length === 1) {
    if (event.key.toLowerCase() === normalized) return true;
    // macOS 上 Option + 字母会改变 event.key（例如 Option+W 输入 ∑），
    // 用物理键 code 兼容该平台的 Alt/Option 组合。
    if (event.altKey && /[a-z]/.test(normalized)) {
      return event.code === `Key${normalized.toUpperCase()}`;
    }
    return false;
  }
  return event.key.toLowerCase() === normalized;
}

/** 判断键盘事件是否匹配平台无关快捷键定义。 */
export function matchesShortcut(
  event: KeyboardEvent,
  keys: string,
  isMac: boolean = isMacPlatform(),
): boolean {
  const parts = keys.split('+').filter(Boolean);
  const key = parts[parts.length - 1];
  if (!key) return false;

  const modifiers = new Set(parts.slice(0, -1));
  const expectedMeta = isMac && modifiers.has('Mod');
  const expectedCtrl = (!isMac && modifiers.has('Mod')) || modifiers.has('Ctrl');
  const expectedAlt = modifiers.has('Alt');
  const expectedShift = modifiers.has('Shift');

  if (event.metaKey !== expectedMeta) return false;
  if (event.ctrlKey !== expectedCtrl) return false;
  if (event.altKey !== expectedAlt) return false;
  // `?` 本身需要 Shift 才能输入；不把 Shift 作为定义的一部分。
  if (key !== '?' && event.shiftKey !== expectedShift) return false;

  return keyMatches(event, key);
}
