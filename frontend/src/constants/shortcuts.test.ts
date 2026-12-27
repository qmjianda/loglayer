import { describe, expect, it } from 'vitest';
import { formatShortcut, matchesShortcut, SHORTCUTS } from './shortcuts';

const keyEvent = (init: KeyboardEventInit) => new KeyboardEvent('keydown', init);

describe('shortcuts registry', () => {
  it('收集所有可发现的快捷键且 id 唯一', () => {
    const ids = SHORTCUTS.map((s) => s.id);
    expect(new Set(ids).size).toBe(ids.length);
    expect(ids).toContain('panel.splitRight');
    expect(ids).toContain('panel.splitDown');
    expect(ids).toContain('panel.close');
    expect(ids).toContain('command.palette');
    expect(ids).toContain('command.shortcuts');
    expect(ids).toContain('view.collapseAll');
  });

  it('全部折叠快捷键按平台显示并兼容物理键 BracketLeft', () => {
    expect(formatShortcut('Mod+Alt+[', true)).toBe('⌘ + ⌥ + [');
    expect(formatShortcut('Mod+Alt+[', false)).toBe('Ctrl + Alt + [');
    expect(
      matchesShortcut(
        keyEvent({ key: '{', code: 'BracketLeft', ctrlKey: true, altKey: true }),
        'Mod+Alt+[',
        false,
      ),
    ).toBe(true);
    expect(
      matchesShortcut(
        keyEvent({ key: '“', code: 'BracketLeft', metaKey: true, altKey: true }),
        'Mod+Alt+[',
        true,
      ),
    ).toBe(true);
    expect(
      matchesShortcut(
        keyEvent({ key: 'x', code: 'KeyX', ctrlKey: true, altKey: true }),
        'Mod+Alt+[',
        false,
      ),
    ).toBe(false);
  });

  it('macOS 使用 Command 符号，其他平台使用 Ctrl', () => {
    expect(formatShortcut('Mod+Shift+P', true)).toBe('⌘ + Shift + P');
    expect(formatShortcut('Mod+Shift+P', false)).toBe('Ctrl + Shift + P');
    expect(formatShortcut('Alt+W', true)).toBe('⌥ + W');
    expect(formatShortcut('Alt+W', false)).toBe('Alt + W');
  });

  it('匹配修饰键与键位（非 macOS）', () => {
    expect(
      matchesShortcut(keyEvent({ key: 'p', ctrlKey: true, shiftKey: true }), 'Mod+Shift+P', false),
    ).toBe(true);
    expect(
      matchesShortcut(keyEvent({ key: 'p', metaKey: true, shiftKey: true }), 'Mod+Shift+P', false),
    ).toBe(false);
    expect(
      matchesShortcut(keyEvent({ key: 'P', ctrlKey: true, shiftKey: true }), 'Mod+Shift+P', false),
    ).toBe(true);
  });

  it('匹配 macOS Command 与反斜杠分屏', () => {
    expect(
      matchesShortcut(keyEvent({ key: 'p', metaKey: true, shiftKey: true }), 'Mod+Shift+P', true),
    ).toBe(true);
    expect(
      matchesShortcut(keyEvent({ key: '\\', code: 'Backslash', ctrlKey: true }), 'Mod+\\', false),
    ).toBe(true);
  });

  it('兼容 macOS Option 字母产生的特殊字符', () => {
    expect(matchesShortcut(keyEvent({ key: '∑', code: 'KeyW', altKey: true }), 'Alt+W', true)).toBe(
      true,
    );
  });

  it('不匹配缺失或多余的修饰键', () => {
    expect(matchesShortcut(keyEvent({ key: 'p', ctrlKey: true }), 'Mod+Shift+P', false)).toBe(
      false,
    );
    expect(
      matchesShortcut(keyEvent({ key: 'p', ctrlKey: true, altKey: true }), 'Mod+P', false),
    ).toBe(false);
  });
});
