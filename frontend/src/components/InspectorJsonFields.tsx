import React from 'react';
import { Highlighter } from 'lucide-react';

export interface InspectorJsonFieldsProps {
  fieldPaths: string[];
  onSelectField: (path: string) => void;
  /** 可选：按字段一键创建 JSON 字段高亮图层；未提供时不展示高亮按钮 */
  onHighlightField?: (path: string) => void;
}

/** JSON Lines 采样字段入口：点击字段生成过滤图层，相邻按钮一键生成高亮图层。 */
export const InspectorJsonFields: React.FC<InspectorJsonFieldsProps> = ({
  fieldPaths,
  onSelectField,
  onHighlightField,
}) => {
  if (fieldPaths.length === 0) return null;

  return (
    <div data-testid="json-fields-section" className="border-b border-theme-subtle">
      <div className="flex items-center px-3 py-2 bg-header border-b border-theme-subtle select-none">
        <span className="text-[10px] uppercase font-black tracking-wider opacity-60">
          JSON 字段
        </span>
        <span className="ml-2 text-[9px] bg-theme-elevated px-1.5 py-0.5 rounded text-theme-muted font-mono border border-theme-subtle">
          {fieldPaths.length}
        </span>
      </div>
      <div className="p-2 flex flex-wrap gap-1 bg-theme-surface">
        {fieldPaths.map((path) => (
          <div
            key={path}
            className="inline-flex items-stretch rounded border border-theme-subtle bg-theme-elevated overflow-hidden"
          >
            <button
              type="button"
              onClick={() => onSelectField(path)}
              aria-label={`按字段 ${path} 过滤`}
              title={`按字段 ${path} 过滤`}
              className="text-[10px] font-mono px-1.5 py-0.5 text-theme-secondary hover:text-theme-primary hover:bg-theme-hover cursor-pointer"
            >
              {path}
            </button>
            {onHighlightField && (
              <button
                type="button"
                onClick={() => onHighlightField(path)}
                aria-label={`按字段 ${path} 高亮`}
                title={`按字段 ${path} 高亮（生成 JSON 字段高亮图层）`}
                className="px-1 flex items-center border-l border-theme-subtle text-theme-muted hover:text-amber-500 hover:bg-theme-hover cursor-pointer"
              >
                <Highlighter size={10} />
              </button>
            )}
          </div>
        ))}
      </div>
    </div>
  );
};
