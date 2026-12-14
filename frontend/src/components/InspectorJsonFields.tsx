import React from 'react';

export interface InspectorJsonFieldsProps {
  fieldPaths: string[];
  onSelectField: (path: string) => void;
}

/** JSON Lines 采样字段入口：点击字段生成预填的 JSON 字段过滤图层配置。 */
export const InspectorJsonFields: React.FC<InspectorJsonFieldsProps> = ({
  fieldPaths,
  onSelectField,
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
          <button
            key={path}
            type="button"
            onClick={() => onSelectField(path)}
            aria-label={`按字段 ${path} 过滤`}
            title={`按字段 ${path} 过滤`}
            className="text-[10px] font-mono px-1.5 py-0.5 rounded border border-theme-subtle bg-theme-elevated text-theme-secondary hover:text-theme-primary hover:border-blue-500/60 cursor-pointer"
          >
            {path}
          </button>
        ))}
      </div>
    </div>
  );
};
