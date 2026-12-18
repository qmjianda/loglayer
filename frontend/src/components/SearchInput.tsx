import React from 'react';

interface SearchInputProps {
  value: string;
  onChange: (value: string) => void;
  config: {
    regex?: boolean;
    caseSensitive?: boolean;
    wholeWord?: boolean;
  };
  onConfigChange: (config: {
    regex?: boolean;
    caseSensitive?: boolean;
    wholeWord?: boolean;
  }) => void;
  placeholder?: string;
  autoFocus?: boolean;
  onMouseEnter?: () => void;
  onMouseLeave?: () => void;
}

export const SearchInput: React.FC<SearchInputProps> = ({
  value,
  onChange,
  config,
  onConfigChange,
  placeholder = '搜索...',
  autoFocus = false,
  onMouseEnter,
  onMouseLeave,
}) => {
  return (
    <div
      className="relative flex items-center w-full group"
      onMouseEnter={onMouseEnter}
      onMouseLeave={onMouseLeave}
    >
      <input
        type="text"
        className="bg-primary border border-default px-2 py-1 pr-20 text-[12px] rounded text-primary w-full focus:outline-none focus:border-theme-accent select-text"
        value={value}
        onChange={(e) => onChange(e.target.value)}
        placeholder={placeholder}
        aria-label={placeholder}
        autoFocus={autoFocus}
        onMouseDown={(e) => e.stopPropagation()}
      />
      <div className="absolute right-1 flex items-center space-x-0.5 pointer-events-auto">
        <button
          type="button"
          aria-pressed={Boolean(config.caseSensitive)}
          onClick={(e) => {
            e.stopPropagation();
            onConfigChange({ ...config, caseSensitive: !config.caseSensitive });
          }}
          className={`w-5 h-5 flex items-center justify-center rounded text-[11px] transition-colors ${config.caseSensitive ? 'bg-theme-accent-strong text-white' : 'text-muted hover:bg-theme-hover'}`}
          title="区分大小写 (Alt+C)"
          aria-label="区分大小写"
        >
          Aa
        </button>
        <button
          type="button"
          aria-pressed={Boolean(config.wholeWord)}
          onClick={(e) => {
            e.stopPropagation();
            onConfigChange({ ...config, wholeWord: !config.wholeWord });
          }}
          className={`w-5 h-5 flex items-center justify-center rounded text-[11px] transition-colors ${config.wholeWord ? 'bg-theme-accent-strong text-white' : 'text-muted hover:bg-theme-hover'}`}
          title="全字匹配 (Alt+W)"
          aria-label="全字匹配"
        >
          <svg
            className="w-3 h-3"
            fill="none"
            stroke="currentColor"
            viewBox="0 0 24 24"
            aria-hidden="true"
          >
            <path strokeWidth="2.5" d="M3 12h18M3 6h18M3 18h18" />
          </svg>
        </button>
        <button
          type="button"
          aria-pressed={Boolean(config.regex)}
          onClick={(e) => {
            e.stopPropagation();
            onConfigChange({ ...config, regex: !config.regex });
          }}
          className={`w-5 h-5 flex items-center justify-center rounded text-[11px] transition-colors ${config.regex ? 'bg-theme-accent-strong text-white' : 'text-muted'}`}
          title="使用正则表达式 (Alt+R)"
          aria-label="使用正则表达式"
        >
          .*
        </button>
      </div>
    </div>
  );
};
