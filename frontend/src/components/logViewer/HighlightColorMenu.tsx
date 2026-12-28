import React, { useEffect, useRef, useState } from 'react';
import { getMenuItems } from '../../utils/keyboard';
import {
  RECOMMENDED_COLORS,
  RECENT_COLORS_LIMIT,
  getRecentColors,
  addRecentColor,
} from '../../constants/colors';

interface HighlightColorMenuProps {
  onPick: (color: string) => void;
  /** 作为右键菜单项渲染时提供 menuitem 语义；独立使用时保持普通按钮 */
  asMenuItem?: boolean;
}

// 色板子菜单宽度（min-w-[132px]）与视口边缘留白；右侧放不下时向左展开
const SUBMENU_WIDTH = 132;
const VIEWPORT_MARGIN = 8;

export const HighlightColorMenu: React.FC<HighlightColorMenuProps> = ({
  onPick,
  asMenuItem = false,
}) => {
  const [open, setOpen] = useState(false);
  const [flipLeft, setFlipLeft] = useState(false);
  const anchorRef = useRef<HTMLDivElement>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const submenuRef = useRef<HTMLDivElement>(null);
  // 仅在键盘主动展开时把焦点移入首个子项；鼠标 hover 展开不抢焦点
  const focusFirstOnOpenRef = useRef(false);
  const recent = getRecentColors();

  const handlePick = (color: string) => {
    addRecentColor(color);
    onPick(color);
    setOpen(false);
  };

  // 依据锚点位置决定色板展开方向，避免在侧栏/视口右缘溢出
  const updatePlacement = () => {
    const rect = anchorRef.current?.getBoundingClientRect();
    if (!rect) return;
    setFlipLeft(window.innerWidth - rect.right < SUBMENU_WIDTH + VIEWPORT_MARGIN);
  };

  const focusFirstSwatch = () => {
    getMenuItems(submenuRef.current)[0]?.focus();
  };

  const openSubmenu = (focusFirst: boolean) => {
    focusFirstOnOpenRef.current = focusFirst;
    updatePlacement();
    setOpen(true);
  };

  const closeSubmenu = (restoreFocus: boolean) => {
    focusFirstOnOpenRef.current = false;
    setOpen(false);
    if (restoreFocus) triggerRef.current?.focus();
  };

  const handleOpen = () => {
    openSubmenu(false);
  };

  // 键盘展开后子菜单方完成渲染，此时把焦点移入首个色块
  useEffect(() => {
    if (!open || !focusFirstOnOpenRef.current) return;
    focusFirstOnOpenRef.current = false;
    focusFirstSwatch();
  }, [open]);

  // 子菜单展开时在 window 捕获阶段优先消费 Escape：
  // 只收起子菜单并把焦点还给触发项，避免被父级 document 捕获监听直接关闭整棵菜单。
  useEffect(() => {
    if (!open) return;
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key !== 'Escape') return;
      if (!anchorRef.current?.contains(document.activeElement)) return;
      event.preventDefault();
      event.stopPropagation();
      closeSubmenu(true);
    };
    window.addEventListener('keydown', handleKeyDown, true);
    return () => window.removeEventListener('keydown', handleKeyDown, true);
  }, [open]);

  const handleTriggerKeyDown = (event: React.KeyboardEvent) => {
    if (event.key === 'ArrowRight') {
      event.preventDefault();
      event.stopPropagation();
      if (open) focusFirstSwatch();
      else openSubmenu(true);
      return;
    }
    if (event.key === 'ArrowLeft') {
      if (!open) return;
      event.preventDefault();
      event.stopPropagation();
      closeSubmenu(true);
      return;
    }
    if (event.key === 'Enter' || event.key === ' ') {
      // 由触发器自行展开并聚焦首项，避免原生 click 只切换展开态不移动焦点
      event.preventDefault();
      event.stopPropagation();
      if (open) focusFirstSwatch();
      else openSubmenu(true);
    }
  };

  const handleSubmenuKeyDown = (event: React.KeyboardEvent) => {
    if (event.key !== 'ArrowLeft' && event.key !== 'Escape') return;
    event.preventDefault();
    event.stopPropagation();
    closeSubmenu(true);
  };

  return (
    <div
      ref={anchorRef}
      className="relative"
      onMouseEnter={handleOpen}
      onMouseLeave={() => closeSubmenu(false)}
    >
      <button
        ref={triggerRef}
        type="button"
        role={asMenuItem ? 'menuitem' : undefined}
        className="w-full text-left px-3 py-1.5 hover:bg-theme-accent-strong hover:text-white focus-visible:bg-theme-accent-strong focus-visible:text-white text-theme-primary flex items-center gap-2"
        onClick={() => {
          if (!open) openSubmenu(false);
          else closeSubmenu(false);
        }}
        onKeyDown={handleTriggerKeyDown}
        aria-expanded={open}
        aria-haspopup="menu"
      >
        <svg className="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
          <path
            strokeLinecap="round"
            strokeLinejoin="round"
            strokeWidth="2"
            d="M11 4a2 2 0 114 0v1a1 1 0 001 1h3a1 1 0 011 1v3a1 1 0 01-1 1h-1a2 2 0 100 4h1a1 1 0 011 1v3a1 1 0 01-1 1h-3a1 1 0 01-1-1v-1a2 2 0 10-4 0v1a1 1 0 01-1 1H7a1 1 0 01-1-1v-3a1 1 0 00-1-1H4a2 2 0 110-4h1a1 1 0 001-1V7a1 1 0 011-1h3a1 1 0 001-1V4z"
          />
        </svg>
        高亮
        <svg className="w-3 h-3 ml-auto text-theme-muted" fill="currentColor" viewBox="0 0 20 20">
          <path
            fillRule="evenodd"
            d="M7.293 14.707a1 1 0 010-1.414L10.586 10 7.293 6.707a1 1 0 011.414-1.414l4 4a1 1 0 010 1.414l-4 4a1 1 0 01-1.414 0z"
            clipRule="evenodd"
          />
        </svg>
      </button>

      {open && (
        <div
          ref={submenuRef}
          data-testid="highlight-color-submenu"
          role="menu"
          aria-label="高亮颜色"
          onKeyDown={handleSubmenuKeyDown}
          className={`absolute top-0 bg-theme-surface border border-theme-default shadow-2xl rounded p-2 z-[1001] min-w-[132px] -mt-2 pt-3 ${
            flipLeft ? 'right-full -mr-1 pr-2.5' : 'left-full -ml-1 pl-2.5'
          }`}
        >
          {recent.length > 0 && (
            <div className="mb-1.5">
              <div className="text-[11px] text-theme-muted uppercase tracking-wide mb-1">最近</div>
              <div className="flex flex-wrap gap-1.5 w-[116px]">
                {recent.slice(0, RECENT_COLORS_LIMIT).map((c) => (
                  <button
                    key={c}
                    type="button"
                    role="menuitem"
                    tabIndex={-1}
                    title={c}
                    aria-label={c}
                    onClick={() => handlePick(c)}
                    className="w-4 h-4 shrink-0 rounded border border-black/30 hover:scale-110 transition-transform cursor-pointer"
                    style={{ backgroundColor: c }}
                  />
                ))}
              </div>
            </div>
          )}
          <div className="flex flex-wrap gap-1.5 w-[116px]">
            {RECOMMENDED_COLORS.map((c) => (
              <button
                key={c}
                type="button"
                role="menuitem"
                tabIndex={-1}
                title={c}
                aria-label={c}
                onClick={() => handlePick(c)}
                className="w-4 h-4 shrink-0 rounded border border-black/30 hover:scale-110 transition-transform cursor-pointer"
                style={{ backgroundColor: c }}
              />
            ))}
          </div>
        </div>
      )}
    </div>
  );
};
