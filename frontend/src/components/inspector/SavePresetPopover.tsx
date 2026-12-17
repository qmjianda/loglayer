import React, { useEffect, useRef, useState } from 'react';

interface SavePresetPopoverProps {
  onConfirm: (name: string) => void;
  onClose: () => void;
}

/** 保存为预设的命名浮层。 */
export const SavePresetPopover: React.FC<SavePresetPopoverProps> = ({ onConfirm, onClose }) => {
  const [name, setName] = useState('');
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const timer = setTimeout(() => inputRef.current?.focus(), 0);
    return () => clearTimeout(timer);
  }, []);

  const confirm = () => {
    if (!name.trim()) return;
    onConfirm(name);
    onClose();
  };

  return (
    <div
      className="absolute right-0 top-full mt-1 w-56 bg-theme-surface border border-theme-default shadow-2xl rounded p-2 z-[100]"
      onMouseDown={(e) => e.stopPropagation()}
    >
      <input
        ref={inputRef}
        value={name}
        onChange={(e) => setName(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Enter') confirm();
          if (e.key === 'Escape') {
            e.preventDefault();
            e.stopPropagation();
            onClose();
          }
        }}
        placeholder="输入预设名称..."
        aria-label="预设名称"
        className="w-full bg-theme-base border border-theme-accent text-[12px] px-2 py-1.5 rounded text-theme-primary outline-none mb-2"
      />
      <div className="flex gap-1.5">
        <button
          onClick={confirm}
          disabled={!name.trim()}
          className="flex-1 py-1 rounded text-[11px] font-bold bg-theme-accent-strong hover:brightness-90 text-white transition-colors disabled:opacity-40 disabled:cursor-not-allowed"
        >
          确认
        </button>
        <button
          onClick={onClose}
          className="flex-1 py-1 rounded text-[11px] bg-theme-header border border-theme-default text-theme-muted hover:text-theme-primary transition-colors"
        >
          取消
        </button>
      </div>
    </div>
  );
};
