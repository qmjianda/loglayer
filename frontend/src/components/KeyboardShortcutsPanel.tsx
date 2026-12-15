import { useCallback, useEffect, useMemo, useState } from 'react';
import { Keyboard, Search, X } from 'lucide-react';
import {
  SHORTCUTS,
  SHORTCUT_CATEGORIES,
  formatShortcut,
  type ShortcutDefinition,
} from '../constants/shortcuts';

interface KeyboardShortcutsPanelProps {
  isOpen?: boolean;
  onClose?: () => void;
}

function matchesQuery(shortcut: ShortcutDefinition, query: string): boolean {
  const needle = query.trim().toLowerCase();
  if (!needle) return true;
  return [
    shortcut.description,
    shortcut.category,
    shortcut.keys,
    formatShortcut(shortcut.keys),
  ].some((value) => value.toLowerCase().includes(needle));
}

export const KeyboardShortcutsPanel: React.FC<KeyboardShortcutsPanelProps> = ({
  isOpen: externalIsOpen,
  onClose,
}) => {
  const [internalIsOpen, setInternalIsOpen] = useState(false);
  const [query, setQuery] = useState('');
  const isOpen = externalIsOpen ?? internalIsOpen;
  const close = useCallback(() => {
    if (onClose) onClose();
    else setInternalIsOpen(false);
  }, [onClose]);

  useEffect(() => {
    if (isOpen) setQuery('');
  }, [isOpen]);

  useEffect(() => {
    if (!isOpen) return;
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        close();
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [isOpen, close]);

  const groups = useMemo(() => {
    return SHORTCUT_CATEGORIES.map((category) => ({
      category,
      shortcuts: SHORTCUTS.filter(
        (shortcut) => shortcut.category === category && matchesQuery(shortcut, query),
      ),
    })).filter((group) => group.shortcuts.length > 0);
  }, [query]);

  if (!isOpen) return null;

  return (
    <div
      className="fixed inset-0 z-[100] flex items-center justify-center bg-black/50 p-4"
      onClick={close}
    >
      <div
        className="bg-theme-surface border border-theme-default rounded-lg shadow-2xl w-[680px] max-h-[82vh] overflow-hidden flex flex-col"
        onClick={(event) => event.stopPropagation()}
        data-testid="keyboard-shortcuts-panel"
      >
        <div className="flex items-center justify-between px-4 py-3 border-b border-theme-subtle shrink-0">
          <div className="flex items-center gap-2 min-w-0">
            <Keyboard size={16} className="text-theme-muted shrink-0" />
            <div className="min-w-0">
              <h2 className="text-sm font-semibold text-theme-primary">键盘快捷键</h2>
              <p className="text-[10px] text-theme-muted mt-0.5">
                macOS 使用 Command（⌘），Windows/Linux 使用 Ctrl
              </p>
            </div>
          </div>
          <button
            onClick={close}
            className="p-1 rounded text-theme-muted hover:text-theme-primary hover:bg-theme-hover transition-colors"
            aria-label="关闭快捷键面板"
          >
            <X size={16} />
          </button>
        </div>

        <div className="px-4 py-2 border-b border-theme-subtle shrink-0">
          <div className="flex items-center gap-2 bg-theme-base border border-theme-default rounded px-2">
            <Search size={13} className="text-theme-muted shrink-0" />
            <input
              type="text"
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder="搜索快捷键"
              aria-label="搜索快捷键"
              className="w-full bg-transparent text-theme-primary text-xs py-1.5 outline-none placeholder:text-theme-muted"
              autoFocus
            />
            {query && (
              <button
                type="button"
                onClick={() => setQuery('')}
                className="p-0.5 text-theme-muted hover:text-theme-primary"
                aria-label="清空快捷键搜索"
              >
                <X size={12} />
              </button>
            )}
          </div>
        </div>

        <div className="p-4 overflow-y-auto custom-scrollbar">
          {groups.length === 0 ? (
            <div className="py-10 text-center text-xs text-theme-muted">没有匹配的快捷键</div>
          ) : (
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-x-6 gap-y-5">
              {groups.map((group) => (
                <div key={group.category}>
                  <h3 className="text-[10px] uppercase font-bold text-theme-muted mb-2 tracking-wider">
                    {group.category}
                  </h3>
                  <div className="space-y-1">
                    {group.shortcuts.map((shortcut) => (
                      <div
                        key={shortcut.id}
                        className="flex items-center justify-between gap-3 text-xs py-0.5"
                      >
                        <span className="text-theme-secondary">{shortcut.description}</span>
                        <kbd className="shrink-0 px-1.5 py-0.5 bg-theme-elevated border border-theme-default rounded text-theme-primary font-mono text-[10px]">
                          {formatShortcut(shortcut.keys)}
                        </kbd>
                      </div>
                    ))}
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
