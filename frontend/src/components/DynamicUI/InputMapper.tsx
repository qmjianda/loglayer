import React from 'react';
import { LayerUIField } from '../../types';
import { SearchInput } from '../SearchInput';
import { ColorPicker } from './ColorPicker';

interface InputMapperProps {
  field: LayerUIField;
  value: any;
  onChange: (value: any) => void;
  // Options for specific renderings
  isSearchField?: boolean;
  searchConfig?: { regex?: boolean; caseSensitive?: boolean; wholeWord?: boolean };
  onSearchConfigChange?: (config: any) => void;
  autoFocus?: boolean;
}

export const InputMapper: React.FC<InputMapperProps> = ({
  field,
  value,
  onChange,
  isSearchField,
  searchConfig,
  onSearchConfigChange,
  autoFocus = false,
}) => {
  switch (field.type) {
    case 'str':
      if (isSearchField && searchConfig && onSearchConfigChange) {
        return (
          <SearchInput
            value={value || ''}
            onChange={onChange}
            config={searchConfig}
            onConfigChange={onSearchConfigChange}
            placeholder={field.display_name}
            autoFocus={autoFocus}
          />
        );
      }
      return (
        <input
          type="text"
          className="bg-primary border border-default px-2 py-1 text-[12px] rounded text-primary w-full focus:outline-none focus:border-theme-accent"
          value={value || ''}
          onChange={(e) => onChange(e.target.value)}
          placeholder={field.display_name}
          aria-label={field.display_name}
        />
      );

    case 'search':
      return (
        <SearchInput
          value={value || ''}
          onChange={onChange}
          config={
            searchConfig || {
              regex: (field as any).regex,
              caseSensitive: (field as any).caseSensitive,
              wholeWord: (field as any).wholeWord,
            }
          }
          onConfigChange={onSearchConfigChange ?? (() => {})}
          placeholder={field.display_name}
        />
      );

    case 'int':
      return (
        <input
          type="number"
          className="bg-primary border border-default px-2 py-1 text-[12px] rounded text-primary w-20 focus:outline-none focus:border-theme-accent"
          value={value ?? ''}
          min={field.min}
          max={field.max}
          aria-label={field.display_name}
          onChange={(e) => {
            const parsed = parseInt(e.target.value, 10);
            if (Number.isNaN(parsed)) {
              onChange(field.min ?? 0);
              return;
            }
            const min = field.min ?? Number.NEGATIVE_INFINITY;
            const max = field.max ?? Number.POSITIVE_INFINITY;
            onChange(Math.min(max, Math.max(min, parsed)));
          }}
        />
      );

    case 'range': {
      const min = typeof field.min === 'number' ? field.min : 0;
      const max = typeof field.max === 'number' ? field.max : 100;
      const fallback =
        typeof field.value === 'number' && Number.isFinite(field.value) ? field.value : 100;
      const raw = typeof value === 'number' && Number.isFinite(value) ? value : fallback;
      const rangeValue = Math.min(max, Math.max(min, raw));
      return (
        <div className="flex items-center space-x-2 w-full">
          <input
            type="range"
            className="w-full h-1 bg-theme-default rounded appearance-none accent-primary-color cursor-pointer"
            value={rangeValue}
            min={min}
            max={max}
            aria-label={field.display_name}
            onChange={(e) => onChange(parseInt(e.target.value, 10))}
          />
          <span className="text-[11px] text-info font-mono w-8 text-right">{rangeValue}%</span>
        </div>
      );
    }

    case 'bool':
      return (
        <label className="flex items-center space-x-2 cursor-pointer group">
          <input
            type="checkbox"
            className="sr-only peer"
            checked={!!value}
            onChange={(e) => onChange(e.target.checked)}
          />
          <div
            className={`w-3.5 h-3.5 rounded border flex items-center justify-center transition-colors peer-focus-visible:ring-2 peer-focus-visible:ring-theme-accent peer-focus-visible:ring-offset-1 ${value ? 'bg-theme-accent-strong border-theme-accent' : 'border-default group-hover:border-theme-default'}`}
          >
            {value && (
              <svg
                className="w-2.5 h-2.5 text-white"
                fill="none"
                stroke="currentColor"
                viewBox="0 0 24 24"
                aria-hidden="true"
              >
                <path strokeWidth="4" d="M5 13l4 4L19 7" />
              </svg>
            )}
          </div>
          <span className="text-[12px] text-theme-secondary group-hover:text-theme-primary">
            {field.display_name}
          </span>
        </label>
      );

    case 'dropdown':
      return (
        <select
          className="bg-primary border border-default px-1 py-1 text-[12px] rounded text-primary focus:outline-none focus:border-theme-accent"
          value={value || ''}
          aria-label={field.display_name}
          onChange={(e) => onChange(e.target.value)}
        >
          {field.options?.map((opt) => {
            const isObj = typeof opt === 'object' && opt !== null;
            const optValue = isObj ? (opt as any).value : opt;
            const optLabel = isObj ? (opt as any).label : opt;
            return (
              <option key={optValue} value={optValue}>
                {optLabel}
              </option>
            );
          })}
        </select>
      );

    case 'color': {
      const fallbackColor =
        typeof field.value === 'string' && field.value.trim() ? field.value.trim() : '#3b82f6';
      const colorValue = typeof value === 'string' && value.trim() ? value.trim() : fallbackColor;
      return (
        <div className="flex items-center space-x-2">
          <ColorPicker
            selectedColor={colorValue}
            onColorChange={onChange}
            setDragDisabled={() => {}} // We might want to pass this up if needed
          />
        </div>
      );
    }

    case 'multiselect':
      // For multi-select (e.g., Log Levels), we use the signature button style
      return (
        <div className="flex flex-wrap gap-1">
          {field.options?.map((opt) => {
            const isObj = typeof opt === 'object' && opt !== null;
            const optValue = isObj ? (opt as any).value : opt;
            const optLabel = isObj ? (opt as any).label : opt;
            const isActive = Array.isArray(value) && value.includes(optValue);
            return (
              <button
                key={optValue}
                type="button"
                aria-pressed={isActive}
                onClick={() => {
                  const newValue = isActive
                    ? (value as string[]).filter((v) => v !== optValue)
                    : [...((value as string[]) || []), optValue];
                  onChange(newValue);
                }}
                className={`px-2 py-0.5 rounded text-[11px] font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-theme-accent ${
                  isActive
                    ? 'bg-theme-accent-strong text-white'
                    : 'bg-theme-elevated text-theme-muted hover:bg-theme-hover hover:text-theme-secondary'
                }`}
              >
                {optLabel}
              </button>
            );
          })}
        </div>
      );
    default:
      return <div className="text-theme-danger text-[11px]">未知字段类型：{field.type}</div>;
  }
};
