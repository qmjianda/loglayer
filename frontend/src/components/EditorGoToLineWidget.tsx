import React, { useEffect, useRef, useState } from 'react';

interface EditorGoToLineWidgetProps {
  totalLines: number;
  /** 当前高亮行（1-based）；打开时预填并全选 */
  currentLine?: number;
  onGo: (line: number) => void;
  onClose: () => void;
  /**
   * 聚焦请求计数（Ctrl+G 幂等守卫）：widget 已打开时再次按下 Ctrl+G，
   * 全局处理递增该计数 → 输入框重新聚焦并全选，不新建实例。
   */
  focusRequest?: number;
}

export const EditorGoToLineWidget: React.FC<EditorGoToLineWidgetProps> = ({
  totalLines,
  currentLine,
  onGo,
  onClose,
  focusRequest = 0,
}) => {
  const [value, setValue] = useState(currentLine && currentLine > 0 ? String(currentLine) : '');
  const inputRef = useRef<HTMLInputElement>(null);
  const lastFocusRequestRef = useRef(focusRequest);

  useEffect(() => {
    inputRef.current?.focus({ preventScroll: true });
    inputRef.current?.select();
  }, []);

  // focusRequest 递增：重新聚焦已有输入框（不重建实例）
  useEffect(() => {
    if (focusRequest === lastFocusRequestRef.current) return;
    lastFocusRequestRef.current = focusRequest;
    inputRef.current?.focus({ preventScroll: true });
    inputRef.current?.select();
  }, [focusRequest]);

  const parsed = parseInt(value, 10);
  const isValid = !value || (parsed > 0 && parsed <= totalLines);

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === 'Enter') {
      e.preventDefault();
      if (isValid && !Number.isNaN(parsed) && parsed > 0) {
        onGo(parsed);
      } else {
        inputRef.current?.select();
      }
    } else if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      onClose();
    }
  };

  return (
    <div
      className="fixed top-0 left-1/2 -translate-x-1/2 z-[60] w-[400px] animate-in slide-in-from-top-4 duration-150"
      role="dialog"
      aria-label="跳转到行"
      data-testid="goto-line-widget"
    >
      <div className="bg-theme-surface shadow-2xl rounded-b border border-t-0 border-theme-default p-2">
        <div
          className={`flex items-center bg-theme-base border rounded overflow-hidden transition-colors ${
            isValid ? 'border-theme-accent/50' : 'border-theme-danger'
          }`}
        >
          <div className="px-2 text-theme-muted text-xs select-none" aria-hidden="true">
            :
          </div>
          <input
            ref={inputRef}
            type="text"
            inputMode="numeric"
            autoComplete="off"
            value={value}
            aria-label="跳转到行"
            aria-invalid={!isValid}
            aria-describedby={!isValid ? 'goto-line-error' : undefined}
            onChange={(e) => setValue(e.target.value.replace(/[^0-9]/g, ''))}
            onKeyDown={handleKeyDown}
            placeholder={`输入行号 (1 到 ${totalLines.toLocaleString()})`}
            className="bg-transparent text-theme-primary text-xs px-1 py-1.5 w-full focus:outline-none placeholder:text-theme-muted"
          />
        </div>
        {!isValid && (
          <div
            id="goto-line-error"
            className="text-[11px] text-theme-danger mt-1 px-1"
            role="alert"
          >
            行号必须在 1 到 {totalLines.toLocaleString()} 之间
          </div>
        )}
        <div className="mt-2 flex justify-between items-center px-1">
          <span className="text-[11px] text-theme-muted uppercase tracking-tighter font-bold">
            跳转到行 · 共 {totalLines.toLocaleString()} 行
          </span>
          <div className="flex space-x-2">
            <span className="text-[11px] text-theme-muted bg-theme-elevated px-1 rounded flex items-center">
              ENTER 跳转
            </span>
            <span className="text-[11px] text-theme-muted bg-theme-elevated px-1 rounded flex items-center">
              ESC 取消
            </span>
          </div>
        </div>
      </div>
    </div>
  );
};
