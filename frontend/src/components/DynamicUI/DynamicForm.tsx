import React from 'react';
import { LayerRegistryEntry, LayerUIField } from '../../types';
import { InputMapper } from './InputMapper';

interface DynamicFormProps {
  registryEntry: LayerRegistryEntry;
  config: any;
  onUpdate: (update: any) => void;
  fileId?: string | null;
  autoFocusQuery?: boolean;
}

export const DynamicForm: React.FC<DynamicFormProps> = ({
  registryEntry,
  config = {},
  onUpdate,
  fileId: _fileId,
  autoFocusQuery = false,
}) => {
  const fields = Array.isArray(registryEntry.ui_schema) ? registryEntry.ui_schema : [];

  if (registryEntry.type === 'TIME_RANGE') {
    return (
      <div className="space-y-3">
        {fields.map((field) => (
          <div key={field.name} className="flex flex-col space-y-1">
            {field.type !== 'bool' && (
              <span className="text-[11px] text-theme-muted font-medium uppercase tracking-tight">
                {field.display_name}
              </span>
            )}
            <InputMapper
              field={field}
              value={config[field.name]}
              onChange={(v) => onUpdate({ [field.name]: v })}
            />
          </div>
        ))}
      </div>
    );
  }

  // Special compact layout for JSON field layers (handles many-ish fields without scrolling)
  if (registryEntry.type === 'JSON_FIELD' || registryEntry.type === 'JSON_FIELD_HIGHLIGHT') {
    const fieldField = fields.find((f) => f.name === 'field');
    const operatorField = fields.find((f) => f.name === 'operator');
    const valueField = fields.find((f) => f.name === 'value');
    const ignoreCaseField = fields.find((f) => f.name === 'ignoreCase');
    const colorField = fields.find((f) => f.name === 'color');
    const opacityField = fields.find((f) => f.name === 'opacity');
    const operatorValue = config['operator'] ?? operatorField?.value ?? 'equals';
    const showValue = String(operatorValue) !== 'exists';

    return (
      <div className="space-y-2.5">
        {fieldField && (
          <div className="flex flex-col space-y-1">
            <span className="text-[11px] text-theme-muted font-medium uppercase tracking-tight">
              {fieldField.display_name}
            </span>
            <InputMapper
              field={fieldField}
              value={config[fieldField.name]}
              onChange={(v) => onUpdate({ [fieldField.name]: v })}
            />
            {fieldField.info && (
              <span className="text-[11px] text-theme-muted italic leading-tight">
                {fieldField.info}
              </span>
            )}
          </div>
        )}

        <div className="flex items-end gap-2">
          {operatorField && (
            <div className="shrink-0 flex flex-col space-y-1">
              <span className="text-[11px] text-theme-muted font-medium uppercase tracking-tight">
                {operatorField.display_name}
              </span>
              <InputMapper
                field={operatorField}
                value={operatorValue}
                onChange={(v) => onUpdate({ [operatorField.name]: v })}
              />
            </div>
          )}
          {showValue && valueField && (
            <div className="flex-1 min-w-0 flex flex-col space-y-1">
              <span className="text-[11px] text-theme-muted font-medium uppercase tracking-tight">
                {valueField.display_name}
              </span>
              <InputMapper
                field={valueField}
                value={config[valueField.name]}
                onChange={(v) => onUpdate({ [valueField.name]: v })}
              />
            </div>
          )}
        </div>

        {showValue && valueField?.info && (
          <span className="text-[11px] text-theme-muted italic leading-tight">
            {valueField.info}
          </span>
        )}

        {ignoreCaseField && (
          <InputMapper
            field={ignoreCaseField}
            value={config[ignoreCaseField.name]}
            onChange={(v) => onUpdate({ [ignoreCaseField.name]: v })}
          />
        )}

        {(colorField || opacityField) && (
          <div className="flex space-x-4 items-start">
            {colorField && (
              <div className="shrink-0 flex flex-col space-y-1">
                <span className="text-[11px] text-theme-muted font-medium uppercase tracking-tight">
                  {colorField.display_name}
                </span>
                <InputMapper
                  field={colorField}
                  value={config[colorField.name]}
                  onChange={(v) => onUpdate({ [colorField.name]: v })}
                />
              </div>
            )}
            {opacityField && (
              <div className="flex-1 flex flex-col space-y-1 pt-0.5">
                <span className="text-[11px] text-theme-muted font-medium uppercase tracking-tight">
                  {opacityField.display_name}
                </span>
                <InputMapper
                  field={opacityField}
                  value={config[opacityField.name]}
                  onChange={(v) => onUpdate({ [opacityField.name]: v })}
                />
              </div>
            )}
          </div>
        )}
      </div>
    );
  }

  // Generic rendering for all layers
  // Special layout for HIGHLIGHT
  if (registryEntry.type === 'HIGHLIGHT') {
    const queryField = fields.find((f) => f.name === 'query');
    const colorField = fields.find((f) => f.name === 'color');
    const opacityField = fields.find((f) => f.name === 'opacity');

    return (
      <div className="space-y-3">
        {queryField && (
          <InputMapper
            field={queryField}
            value={config[queryField.name]}
            onChange={(v) => onUpdate({ [queryField.name]: v })}
            searchConfig={{
              regex: config['regex'],
              caseSensitive: config['caseSensitive'],
              wholeWord: config['wholeWord'],
            }}
            onSearchConfigChange={(upd) => onUpdate(upd)}
            autoFocus={autoFocusQuery}
          />
        )}

        <div className="flex space-x-4 items-start">
          {colorField && (
            <div className="shrink-0 flex flex-col space-y-1">
              <span className="text-[11px] text-theme-muted font-medium uppercase tracking-tight">
                图层颜色
              </span>
              <InputMapper
                field={colorField}
                value={config[colorField.name]}
                onChange={(v) => onUpdate({ [colorField.name]: v })}
              />
            </div>
          )}
          {opacityField && (
            <div className="flex-1 flex flex-col space-y-1 pt-0.5">
              <span className="text-[11px] text-theme-muted font-medium uppercase tracking-tight">
                不透明度
              </span>
              <InputMapper
                field={opacityField}
                value={config[opacityField.name]}
                onChange={(v) => onUpdate({ [opacityField.name]: v })}
              />
            </div>
          )}
        </div>
      </div>
    );
  }

  return (
    <div className="grid grid-cols-1 gap-3">
      {fields.map((field) => {
        // Skip hidden fields if any (not in schema yet)
        return (
          <div key={field.name} className="flex flex-col space-y-1">
            {field.type !== 'bool' && (
              <span className="text-[11px] text-theme-muted font-medium uppercase tracking-tight">
                {field.display_name}
              </span>
            )}
            <InputMapper
              field={field}
              value={config[field.name]}
              onChange={(v) => onUpdate({ [field.name]: v })}
              searchConfig={
                field.type === 'search'
                  ? {
                      regex: config['regex'],
                      caseSensitive: config['caseSensitive'],
                      wholeWord: config['wholeWord'],
                    }
                  : undefined
              }
              onSearchConfigChange={field.type === 'search' ? (upd) => onUpdate(upd) : undefined}
            />
            {field.info && (
              <span className="text-[11px] text-theme-muted italic leading-tight">
                {field.info}
              </span>
            )}
          </div>
        );
      })}
    </div>
  );
};
