import React, { useState } from 'react';
import { ChevronDown, Highlighter } from 'lucide-react';

export interface InspectorJsonFieldsProps {
  fieldPaths: string[];
  onSelectField: (path: string) => void;
  /** 可选：按字段一键创建 JSON 字段高亮图层；未提供时不展示高亮按钮 */
  onHighlightField?: (path: string) => void;
  /** 可选：字段 → 高频候选值（后端采样，最多 5 个） */
  fieldValues?: Record<string, string[]>;
  /** 可选：点击候选值生成 equals 过滤；未提供时不展示候选值展开按钮 */
  onSelectFieldValue?: (path: string, value: string) => void;
}

/** JSON Lines 采样字段入口：点击字段生成过滤图层，相邻按钮一键高亮/展开候选值。 */
export const InspectorJsonFields: React.FC<InspectorJsonFieldsProps> = ({
  fieldPaths,
  onSelectField,
  onHighlightField,
  fieldValues,
  onSelectFieldValue,
}) => {
  const [expandedPath, setExpandedPath] = useState<string | null>(null);

  if (fieldPaths.length === 0) return null;

  const valuesFor = (path: string): string[] => {
    const raw = fieldValues?.[path];
    return Array.isArray(raw) ? raw.filter((value) => typeof value === 'string') : [];
  };

  return (
    <div data-testid="json-fields-section" className="border-b border-theme-subtle">
      <div className="flex items-center px-3 py-2 bg-header border-b border-theme-subtle select-none">
        <span className="text-[11px] uppercase font-black tracking-wider opacity-60">
          JSON 字段
        </span>
        <span className="ml-2 text-[11px] bg-theme-elevated px-1.5 py-0.5 rounded text-theme-muted font-mono border border-theme-subtle">
          {fieldPaths.length}
        </span>
      </div>
      <div className="p-2 flex flex-wrap items-start gap-1 bg-theme-surface">
        {fieldPaths.map((path) => {
          const values = valuesFor(path);
          const canExpand = values.length > 0 && Boolean(onSelectFieldValue);
          const expanded = expandedPath === path;
          return (
            <div key={path} className="flex flex-col">
              <div className="inline-flex items-stretch rounded border border-theme-subtle bg-theme-elevated overflow-hidden">
                <button
                  type="button"
                  onClick={() => onSelectField(path)}
                  aria-label={`按字段 ${path} 过滤`}
                  title={`按字段 ${path} 过滤`}
                  className="text-[11px] font-mono px-1.5 py-0.5 text-theme-secondary hover:text-theme-primary hover:bg-theme-hover cursor-pointer"
                >
                  {path}
                </button>
                {onHighlightField && (
                  <button
                    type="button"
                    onClick={() => onHighlightField(path)}
                    aria-label={`按字段 ${path} 高亮`}
                    title={`按字段 ${path} 高亮（生成 JSON 字段高亮图层）`}
                    className="px-1 flex items-center border-l border-theme-subtle text-theme-muted hover:text-theme-warning hover:bg-theme-hover cursor-pointer"
                  >
                    <Highlighter size={10} />
                  </button>
                )}
                {canExpand && (
                  <button
                    type="button"
                    onClick={() => setExpandedPath(expanded ? null : path)}
                    aria-label={`显示字段 ${path} 的候选值`}
                    aria-expanded={expanded}
                    title={`显示字段 ${path} 的候选值（Top ${values.length}）`}
                    className="px-1 flex items-center border-l border-theme-subtle text-theme-muted hover:text-theme-primary hover:bg-theme-hover cursor-pointer"
                  >
                    <ChevronDown
                      size={10}
                      className={
                        expanded ? 'rotate-180 transition-transform' : 'transition-transform'
                      }
                    />
                  </button>
                )}
              </div>
              {canExpand && expanded && (
                <div
                  className="flex flex-wrap gap-1 mt-1 pl-1"
                  data-testid={`field-values-${path}`}
                >
                  {values.map((value) => (
                    <button
                      key={value}
                      type="button"
                      onClick={() => onSelectFieldValue?.(path, value)}
                      aria-label={`按字段 ${path} 等于 ${value} 过滤`}
                      title={`按 ${path} = ${value} 过滤`}
                      className="text-[11px] font-mono px-1.5 py-0.5 rounded border border-theme-subtle bg-theme-surface text-theme-secondary hover:text-theme-primary hover:border-theme-accent/60 cursor-pointer max-w-[180px] truncate"
                    >
                      {value}
                    </button>
                  ))}
                </div>
              )}
            </div>
          );
        })}
      </div>
    </div>
  );
};
