import React, { useEffect, useRef } from 'react';
import { createPortal } from 'react-dom';
import { LayerPreset, LayerRegistryEntry, LayerType } from '../../types';
import { useFocusReturn } from '../../hooks/useFocusReturn';
import { getMenuItems, handleMenuKeyDown, syncRovingTabIndex } from '../../utils/keyboard';

const ICON_LIBRARY: Record<string, React.ReactNode> = {
  filter: (
    <svg
      className="w-3.5 h-3.5 text-theme-accent-text"
      fill="none"
      stroke="currentColor"
      strokeWidth="2.5"
      viewBox="0 0 24 24"
    >
      <path d="M3 4h18l-7 9v6l-4 2V13L3 4z" />
    </svg>
  ),
  highlight: (
    <svg className="w-3.5 h-3.5 text-theme-warning" fill="currentColor" viewBox="0 0 24 24">
      <path d="M12 21a9 9 0 110-18 9 9 0 010 18z" />
    </svg>
  ),
  range: (
    <svg
      className="w-3.5 h-3.5 text-theme-teal"
      fill="none"
      stroke="currentColor"
      strokeWidth="2.5"
      viewBox="0 0 24 24"
    >
      <path d="M7 8l-4 4 4 4M17 8l4 4-4 4M13 4l-2 16" />
    </svg>
  ),
  time: (
    <svg
      className="w-3.5 h-3.5 text-theme-violet"
      fill="none"
      stroke="currentColor"
      strokeWidth="2.5"
      viewBox="0 0 24 24"
    >
      <path d="M12 8v4l3 3m6-3a9 9 0 11-18 0 9 9 0 0118 0z" />
    </svg>
  ),
  transform: (
    <svg
      className="w-3.5 h-3.5 text-theme-warning"
      fill="none"
      stroke="currentColor"
      strokeWidth="2.5"
      viewBox="0 0 24 24"
    >
      <path d="M4 4h16v16H4V4zm4 4h8v8H8V8z" />
    </svg>
  ),
  json: (
    <svg
      className="w-3.5 h-3.5 text-theme-cyan"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      viewBox="0 0 24 24"
    >
      <path d="M8 3a2 2 0 00-2 2v3a2 2 0 01-2 2 2 2 0 012 2v3a2 2 0 002 2M16 3a2 2 0 012 2v3a2 2 0 002 2 2 2 0 00-2 2v3a2 2 0 01-2 2" />
    </svg>
  ),
  level: (
    <svg
      className="w-3.5 h-3.5 text-theme-danger"
      fill="none"
      stroke="currentColor"
      strokeWidth="2.5"
      viewBox="0 0 24 24"
    >
      <path d="M12 9v2m0 4h.01m-6.938 4h13.856c1.54 0 2.502-1.667 1.732-3L13.732 4c-.77-1.333-2.694-1.333-3.464 0L3.34 16c-.77 1.333.192 3 1.732 3z" />
    </svg>
  ),
  clock: (
    <svg
      className="w-3.5 h-3.5 text-theme-violet"
      fill="none"
      stroke="currentColor"
      strokeWidth="2.5"
      viewBox="0 0 24 24"
    >
      <path d="M12 8v4l3 3m6-3a9 9 0 11-18 0 9 9 0 0118 0z" />
    </svg>
  ),
  history: (
    <svg
      className="w-3.5 h-3.5 text-theme-violet"
      fill="none"
      stroke="currentColor"
      strokeWidth="2.5"
      viewBox="0 0 24 24"
    >
      <path d="M3 12a9 9 0 109-9 9.75 9.75 0 00-6.74 2.74L3 8M3 3v5h5M12 7v5l4 2" />
    </svg>
  ),
  rowtint: (
    <svg className="w-3.5 h-3.5 text-theme-warning" fill="currentColor" viewBox="0 0 24 24">
      <path d="M4 5h16v3H4V5zm0 5h16v3H4v-3zm0 5h16v3H4v-3z" />
    </svg>
  ),
  bookmark: (
    <svg className="w-3.5 h-3.5 text-theme-warning" fill="currentColor" viewBox="0 0 24 24">
      <path d="M17 3H7c-1.1 0-2 .9-2 2v16l7-3 7 3V5c0-1.1-.9-2-2-2z" />
    </svg>
  ),
  default: (
    <svg className="w-3.5 h-3.5 text-theme-muted" fill="currentColor" viewBox="0 0 24 24">
      <path d="M4 6h16M4 12h16M4 18h16" />
    </svg>
  ),
};

export interface AddLayerMenuProps {
  anchorRect: { top: number; bottom: number; right: number };
  registry: Record<string, LayerRegistryEntry>;
  presets: LayerPreset[];
  onAddLayer: (type: LayerType) => void;
  onApplyPreset: (preset: LayerPreset) => void;
  onDeletePreset: (id: string) => void;
  onClose: () => void;
}

/** 添加图层下拉：核心图层/扩展插件/预设分组，portal 到 body。 */
export const AddLayerMenu: React.FC<AddLayerMenuProps> = ({
  anchorRect,
  registry,
  presets,
  onAddLayer,
  onApplyPreset,
  onDeletePreset,
  onClose,
}) => {
  const menuRef = useRef<HTMLDivElement>(null);
  useFocusReturn(menuRef);

  useEffect(() => {
    const handleClickOutside = (event: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(event.target as Node)) {
        onClose();
      }
    };
    document.addEventListener('mousedown', handleClickOutside);
    return () => document.removeEventListener('mousedown', handleClickOutside);
  }, [onClose]);

  // 键盘可操作：打开即聚焦首个菜单项并建立 roving tabIndex，Escape 关闭并拦截全局冒泡
  useEffect(() => {
    const first = getMenuItems(menuRef.current)[0] ?? null;
    first?.focus();
    syncRovingTabIndex(menuRef.current, first);
  }, []);

  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key !== 'Escape') return;
      event.preventDefault();
      event.stopPropagation();
      onClose();
    };
    window.addEventListener('keydown', handleKeyDown, true);
    return () => window.removeEventListener('keydown', handleKeyDown, true);
  }, [onClose]);

  const entries = Object.values(registry).filter((entry) => !entry.is_system_managed);
  const builtins = entries.filter((entry) => entry.is_builtin);
  const plugins = entries.filter((entry) => !entry.is_builtin);
  const menuHeight = Math.min(320, anchorRect.top - 8);

  return createPortal(
    <div
      ref={menuRef}
      role="menu"
      aria-label="添加图层"
      onKeyDown={(event) => handleMenuKeyDown(event, menuRef.current)}
      onFocus={(event) => syncRovingTabIndex(menuRef.current, event.target as Element)}
      className="fixed bg-theme-surface border border-theme-default shadow-2xl rounded py-1 z-[2000] animate-in fade-in zoom-in-95 duration-100 overflow-y-auto custom-scrollbar"
      style={{
        top: anchorRect.bottom + 4,
        left: Math.max(8, anchorRect.right - 176),
        width: 176,
        maxHeight: menuHeight,
      }}
    >
      <div className="px-3 py-1.5 text-[11px] uppercase font-black text-theme-muted tracking-wider bg-theme-elevated border-b border-theme-subtle">
        核心图层
      </div>
      {builtins.map((entry) => (
        <button
          key={entry.type}
          type="button"
          role="menuitem"
          tabIndex={-1}
          title={entry.description || entry.display_name}
          onClick={(e) => {
            e.stopPropagation();
            onAddLayer(entry.type as LayerType);
            onClose();
          }}
          className="w-full flex items-center px-3 py-1.5 text-[12px] text-theme-primary hover:bg-theme-accent-strong hover:text-white focus-visible:bg-theme-accent-strong focus-visible:text-white transition-colors"
        >
          <span className="mr-3 w-4 flex justify-center shrink-0">
            {ICON_LIBRARY[entry.icon] || ICON_LIBRARY.default}
          </span>
          <span className="truncate text-left">{entry.display_name}</span>
        </button>
      ))}

      {plugins.length > 0 && (
        <>
          <div className="px-3 py-1.5 text-[11px] uppercase font-black text-theme-muted tracking-wider bg-theme-elevated border-y border-theme-subtle mt-1">
            扩展插件
          </div>
          {plugins.map((entry) => (
            <button
              key={entry.type}
              type="button"
              role="menuitem"
              tabIndex={-1}
              title={entry.description || entry.display_name}
              onClick={(e) => {
                e.stopPropagation();
                onAddLayer(entry.type as LayerType);
                onClose();
              }}
              className="w-full flex items-center px-3 py-1.5 text-[12px] text-theme-primary hover:bg-theme-accent-strong hover:text-white focus-visible:bg-theme-accent-strong focus-visible:text-white transition-colors"
            >
              <span className="mr-3 w-4 flex justify-center shrink-0">
                <svg
                  className="w-3.5 h-3.5 text-theme-success"
                  fill="none"
                  stroke="currentColor"
                  viewBox="0 0 24 24"
                >
                  <path
                    strokeWidth="2"
                    d="M11 4a2 2 0 114 0v1a1 1 0 001 1h3a1 1 0 011 1v3a1 1 0 01-1 1h-1a2 2 0 100 4h1a1 1 0 011 1v3a1 1 0 01-1 1h-3a1 1 0 01-1-1v-1a2 2 0 10-4 0v1a1 1 0 01-1 1H7a1 1 0 01-1-1v-3a1 1 0 00-1-1H4a2 2 0 110-4h1a1 1 0 001-1V7a1 1 0 011-1h3a1 1 0 001-1V4z"
                  />
                </svg>
              </span>
              <span className="truncate text-left">{entry.display_name}</span>
            </button>
          ))}
        </>
      )}

      {presets.length > 0 && (
        <>
          <div className="px-3 py-1.5 text-[11px] uppercase font-black text-theme-muted tracking-wider bg-theme-elevated border-y border-theme-subtle mt-1">
            预设
          </div>
          {presets.slice(0, 8).map((preset) => (
            <div key={preset.id} className="relative group/preset">
              <button
                type="button"
                role="menuitem"
                tabIndex={-1}
                onClick={(e) => {
                  e.stopPropagation();
                  onApplyPreset(preset);
                  onClose();
                }}
                className="w-full flex items-center px-3 py-1.5 text-[12px] text-theme-primary hover:bg-theme-accent-strong hover:text-white focus-visible:bg-theme-accent-strong focus-visible:text-white transition-colors"
                title="应用预设（合并语义：同类型图层启用，缺失图层新增）"
              >
                <span className="mr-3 w-4 flex justify-center shrink-0">
                  <svg
                    className="w-3.5 h-3.5 text-theme-teal"
                    fill="none"
                    stroke="currentColor"
                    viewBox="0 0 24 24"
                  >
                    <path
                      strokeLinecap="round"
                      strokeLinejoin="round"
                      strokeWidth="2"
                      d="M14.752 11.168l-3.197-2.132A1 1 0 0010 9.87v4.263a1 1 0 001.555.832l3.197-2.132a1 1 0 000-1.664z"
                    />
                    <path
                      strokeLinecap="round"
                      strokeLinejoin="round"
                      strokeWidth="2"
                      d="M21 12a9 9 0 11-18 0 9 9 0 0118 0z"
                    />
                  </svg>
                </span>
                <span className="truncate text-left">{preset.name}</span>
              </button>
              <button
                type="button"
                role="menuitem"
                tabIndex={-1}
                aria-label="删除预设"
                onClick={(e) => {
                  e.stopPropagation();
                  onDeletePreset(preset.id);
                }}
                className="absolute right-1 top-1/2 -translate-y-1/2 p-1 text-theme-muted opacity-0 group-hover/preset:opacity-100 focus-visible:opacity-100 hover:text-theme-danger transition-opacity"
                title="删除预设"
              >
                <svg className="w-3 h-3" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                  <path
                    strokeWidth="2"
                    d="M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v6m4-6v6m1-10V4a1 1 0 00-1-1h-4a1 1 0 00-1 1v3M4 7h16"
                  />
                </svg>
              </button>
            </div>
          ))}
          {presets.length > 8 && (
            <div className="px-3 py-1.5 text-[11px] text-theme-muted italic">
              共 {presets.length} 个预设（完整管理待扩展）
            </div>
          )}
        </>
      )}
    </div>,
    document.body,
  );
};
