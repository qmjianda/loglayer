import { useEffect, useMemo, useRef, useState } from 'react';
import * as Dialog from '@radix-ui/react-dialog';
import { Search } from 'lucide-react';
import { useDialogFocusReturn } from '../hooks/useDialogFocusReturn';

export interface Command {
  id: string;
  label: string;
  shortcut?: string;
  category?: string;
  action: () => void;
  enabled?: boolean;
}

interface CommandPaletteProps {
  commands: Command[];
  isOpen: boolean;
  onClose: () => void;
}

export const CommandPalette: React.FC<CommandPaletteProps> = ({ commands, isOpen, onClose }) => {
  const [query, setQuery] = useState('');
  const [selectedIndex, setSelectedIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);
  const itemRefs = useRef<Array<HTMLButtonElement | null>>([]);
  const { captureReturnFocus, handleCloseAutoFocus } = useDialogFocusReturn();

  const filteredCommands = useMemo(() => {
    if (!query.trim()) return commands;
    const lowerQuery = query.trim().toLowerCase();
    return commands.filter(
      (cmd) =>
        cmd.label.toLowerCase().includes(lowerQuery) ||
        cmd.category?.toLowerCase().includes(lowerQuery),
    );
  }, [commands, query]);

  const groupedCommands = useMemo(() => {
    const groups: Record<string, Command[]> = {};
    filteredCommands.forEach((cmd) => {
      const category = cmd.category || '其他';
      if (!groups[category]) groups[category] = [];
      groups[category].push(cmd);
    });
    return groups;
  }, [filteredCommands]);

  useEffect(() => {
    if (isOpen) {
      setQuery('');
      setSelectedIndex(0);
    }
  }, [isOpen]);

  const selectableIndexes = useMemo(
    () =>
      filteredCommands
        .map((cmd, index) => (cmd.enabled === false ? -1 : index))
        .filter((index) => index >= 0),
    [filteredCommands],
  );

  // 过滤结果变化后保持选中项有效：当前项被禁用时落到首个可用命令，避免默认高亮禁用项
  useEffect(() => {
    setSelectedIndex((prev) => {
      if (filteredCommands.length === 0) return 0;
      const bounded = Math.min(prev, filteredCommands.length - 1);
      if (selectableIndexes.length === 0) return bounded;
      return filteredCommands[bounded]?.enabled === false ? selectableIndexes[0] : bounded;
    });
  }, [filteredCommands, selectableIndexes]);

  // 键盘导航/过滤后确保选中项滚动到可见区域（长命令列表选中项不因超出视口而不可见）
  useEffect(() => {
    if (!isOpen) return;
    const node = itemRefs.current[selectedIndex];
    if (node && typeof node.scrollIntoView === 'function') {
      node.scrollIntoView({ block: 'nearest' });
    }
  }, [isOpen, selectedIndex, filteredCommands]);

  const moveSelection = (delta: number) => {
    if (selectableIndexes.length === 0) return;
    const currentPosition = selectableIndexes.indexOf(selectedIndex);
    const nextPosition =
      currentPosition === -1
        ? delta > 0
          ? 0
          : selectableIndexes.length - 1
        : (currentPosition + delta + selectableIndexes.length) % selectableIndexes.length;
    setSelectedIndex(selectableIndexes[nextPosition]);
  };

  const execute = (cmd: Command | undefined) => {
    if (!cmd || cmd.enabled === false) return;
    cmd.action();
    onClose();
  };

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      moveSelection(1);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      moveSelection(-1);
    } else if (e.key === 'Enter') {
      e.preventDefault();
      execute(filteredCommands[selectedIndex]);
    }
  };

  if (!isOpen) return null;

  let currentIndex = 0;

  return (
    <Dialog.Root
      open={isOpen}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      <Dialog.Portal>
        <Dialog.Overlay className="fixed inset-0 z-[100] bg-black/50" />
        <Dialog.Content
          aria-modal="true"
          className="fixed left-1/2 top-[15vh] z-[100] w-[560px] max-w-[calc(100vw-2rem)] -translate-x-1/2 overflow-hidden rounded-lg border border-theme-default bg-theme-surface shadow-2xl focus:outline-none text-theme-primary"
          data-testid="command-palette"
          onOpenAutoFocus={(event) => {
            captureReturnFocus();
            event.preventDefault();
            inputRef.current?.focus();
          }}
          onCloseAutoFocus={handleCloseAutoFocus}
        >
          <Dialog.Title className="sr-only">命令面板</Dialog.Title>
          <Dialog.Description className="sr-only">搜索并执行应用命令</Dialog.Description>
          <div className="p-2 border-b border-theme-subtle">
            <div className="flex items-center gap-2 px-2">
              <Search size={14} className="text-theme-muted shrink-0" />
              <input
                ref={inputRef}
                type="text"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                onKeyDown={handleKeyDown}
                placeholder="搜索命令…"
                className="w-full bg-transparent text-theme-primary text-sm px-1 py-2 outline-none placeholder:text-theme-muted"
                aria-label="搜索命令"
              />
            </div>
          </div>
          <div className="max-h-[60vh] overflow-y-auto custom-scrollbar">
            {Object.entries(groupedCommands).map(([category, cmds]) => (
              <div key={category}>
                <div className="px-3 py-1.5 text-[11px] uppercase font-bold text-theme-muted bg-theme-elevated tracking-wider">
                  {category}
                </div>
                {cmds.map((cmd) => {
                  const idx = currentIndex++;
                  const isSelected = idx === selectedIndex;
                  const isDisabled = cmd.enabled === false;
                  return (
                    <button
                      key={cmd.id}
                      ref={(node) => {
                        itemRefs.current[idx] = node;
                      }}
                      disabled={isDisabled}
                      onMouseEnter={() => {
                        if (!isDisabled) setSelectedIndex(idx);
                      }}
                      onClick={() => execute(cmd)}
                      aria-selected={isSelected}
                      className={`w-full flex items-center justify-between gap-3 px-3 py-2 text-sm text-left transition-colors ${
                        isSelected
                          ? 'bg-theme-accent-strong text-white'
                          : 'text-theme-secondary hover:bg-theme-hover'
                      } ${isDisabled ? 'opacity-50 cursor-not-allowed' : 'cursor-pointer'}`}
                    >
                      <span className="truncate">{cmd.label}</span>
                      {cmd.shortcut && (
                        <span
                          className={`shrink-0 text-[11px] font-mono ${
                            isSelected ? 'text-white/80' : 'text-theme-muted'
                          }`}
                        >
                          {cmd.shortcut}
                        </span>
                      )}
                    </button>
                  );
                })}
              </div>
            ))}
            {filteredCommands.length === 0 && (
              <div className="px-3 py-6 text-center text-theme-muted text-sm">
                没有找到匹配的命令
              </div>
            )}
          </div>
          <div className="flex items-center justify-between px-3 py-1.5 border-t border-theme-subtle text-[11px] text-theme-muted shrink-0">
            <span>↑↓ 导航 · Enter 执行 · Esc 关闭</span>
            <span>{filteredCommands.length} 个命令</span>
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
};
