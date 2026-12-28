import React, { useState, useEffect, useRef } from 'react';
import { FoldVertical } from 'lucide-react';
import { useSearchHistory, SearchHistoryItem } from '../hooks/useSearchHistory';
import { handleActivationKey } from '../utils/keyboard';
import { isBackendRegexInvalid } from '../utils/layerValidation';

interface SearchPanelProps {
  onSearch: (query: string) => void;
  config: {
    regex: boolean;
    caseSensitive: boolean;
    wholeWord?: boolean;
    includeHidden?: boolean;
  };
  setConfig: React.Dispatch<
    React.SetStateAction<{
      regex: boolean;
      caseSensitive: boolean;
      wholeWord?: boolean;
      includeHidden?: boolean;
    }>
  >;
  matchCount?: number;
  currentIndex?: number;
  onNavigate?: (direction: 'next' | 'prev') => void;
  /** 外部当前搜索词（切换 tab / find widget）；变化时同步到输入框且不回写 */
  externalQuery?: string;
}

export const SearchPanel: React.FC<SearchPanelProps> = ({
  onSearch,
  config,
  setConfig,
  matchCount = 0,
  currentIndex = 0,
  onNavigate,
  externalQuery = '',
}) => {
  const [inputValue, setInputValue] = useState(externalQuery);
  const [isRegexValid, setIsRegexValid] = useState(true);
  const [showHistory, setShowHistory] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);
  const historyRef = useRef<HTMLDivElement>(null);
  const isFirstRenderRef = useRef(true);
  const externalSyncRef = useRef(false);
  const inputValueRef = useRef(inputValue);
  inputValueRef.current = inputValue;
  const onSearchRef = useRef(onSearch);
  onSearchRef.current = onSearch;

  const { searchHistory, addToHistory, removeFromHistory, clearHistory } = useSearchHistory();

  // 外部查询（切换 tab / find widget）同步到输入框，但不回写 onSearch，
  // 否则会用旧面板的词覆盖新面板的查询并重置其导航位置。
  useEffect(() => {
    if (inputValueRef.current === externalQuery) return;
    externalSyncRef.current = true;
    setInputValue(externalQuery);
  }, [externalQuery]);

  // 搜索触发：统一防抖已在 useSearch（250ms）单层处理，此处直接透传，无第二层防抖。
  // 仅响应输入变化，不因 onSearch 身份变化重复提交。
  useEffect(() => {
    // 首帧：inputValue 来自 externalQuery，不触发 onSearch('')，避免覆盖 find widget 的搜索
    if (isFirstRenderRef.current) {
      isFirstRenderRef.current = false;
      return;
    }
    if (externalSyncRef.current) {
      externalSyncRef.current = false;
      return;
    }
    onSearchRef.current(inputValue);
  }, [inputValue]);

  // 正则合法性校验：与后端 Rust 执行引擎对齐，避免 (?i)/(?P<name>) 等合法构造误报无效。
  useEffect(() => {
    if (config.regex && inputValue) {
      setIsRegexValid(!isBackendRegexInvalid(inputValue));
    } else {
      setIsRegexValid(true);
    }
  }, [inputValue, config.regex]);

  useEffect(() => {
    inputRef.current?.focus();
  }, []);

  // Click outside to close history dropdown
  useEffect(() => {
    const handleClickOutside = (e: MouseEvent) => {
      if (historyRef.current && !historyRef.current.contains(e.target as Node)) {
        setShowHistory(false);
      }
    };
    document.addEventListener('mousedown', handleClickOutside);
    return () => document.removeEventListener('mousedown', handleClickOutside);
  }, []);

  const handleKeyDown = (e: React.KeyboardEvent) => {
    // 处理快捷键
    if (e.altKey) {
      // macOS 上 Option + 字母会改变 event.key，优先用物理键 code 判断；
      // 仅命中已定义快捷键时才阻止默认行为，其他 Alt 组合保持输入法/浏览器默认行为。
      const code = e.code || '';
      if (code === 'KeyC' || e.key === 'c' || e.key === 'C') {
        e.preventDefault();
        setConfig((prev) => ({ ...prev, caseSensitive: !prev.caseSensitive }));
        return;
      }
      if (code === 'KeyW' || e.key === 'w' || e.key === 'W') {
        e.preventDefault();
        setConfig((prev) => ({ ...prev, wholeWord: !prev.wholeWord }));
        return;
      }
      if (code === 'KeyR' || e.key === 'r' || e.key === 'R') {
        e.preventDefault();
        setConfig((prev) => ({ ...prev, regex: !prev.regex }));
        return;
      }
    }

    if (e.key === 'Enter') {
      e.preventDefault();
      // Add to search history on Enter
      if (inputValue.trim()) {
        addToHistory(inputValue, {
          regex: config.regex,
          caseSensitive: config.caseSensitive,
          wholeWord: config.wholeWord,
          includeHidden: Boolean(config.includeHidden),
        });
      }
      if (e.shiftKey) {
        onNavigate?.('prev');
      } else {
        onNavigate?.('next');
      }
    } else if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      setInputValue('');
      setShowHistory(false);
      onSearch('');
    } else if (e.key === 'ArrowDown' && showHistory && searchHistory.length > 0) {
      e.preventDefault();
      setShowHistory(true);
    }
  };

  const clearSearch = () => {
    setInputValue('');
    onSearch('');
    inputRef.current?.focus();
  };

  const handleHistoryClick = (item: SearchHistoryItem) => {
    setInputValue(item.query);
    setConfig((prev) => ({
      ...prev,
      regex: item.config.regex,
      caseSensitive: item.config.caseSensitive,
      wholeWord: item.config.wholeWord || false,
      includeHidden: Boolean(item.config.includeHidden),
    }));
    onSearch(item.query);
    setShowHistory(false);
  };

  const formatTimestamp = (timestamp: number) => {
    const date = new Date(timestamp);
    const now = new Date();
    const diff = now.getTime() - date.getTime();

    if (diff < 60000) return '刚刚';
    if (diff < 3600000) return `${Math.floor(diff / 60000)}分钟前`;
    if (diff < 86400000) return `${Math.floor(diff / 3600000)}小时前`;
    return date.toLocaleDateString('zh-CN');
  };

  return (
    <div className="p-4 flex flex-col shrink-0 min-h-0 max-h-[60%] overflow-y-auto custom-scrollbar select-none border-b border-theme-subtle">
      <div className="flex items-center justify-between mb-4">
        <h2 className="text-[12px] uppercase tracking-wider font-bold opacity-70">搜索</h2>
        {matchCount > 0 && (
          <div className="flex items-center space-x-1">
            <span className="text-[11px] text-theme-muted font-mono">
              {matchCount > 0 ? `${currentIndex} / ${matchCount}` : '无结果'}
            </span>
            <div className="flex ml-2 border-l border-theme-subtle pl-2">
              <button
                type="button"
                aria-label="上一个匹配项"
                onClick={() => onNavigate?.('prev')}
                className="p-1 hover:bg-theme-input rounded text-theme-secondary hover:text-theme-primary transition-colors cursor-pointer"
                title="上一个匹配项 (Shift+Enter)"
              >
                <svg
                  className="w-3 h-3"
                  fill="none"
                  stroke="currentColor"
                  viewBox="0 0 24 24"
                  aria-hidden="true"
                >
                  <path
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    strokeWidth="2.5"
                    d="M5 15l7-7 7 7"
                  />
                </svg>
              </button>
              <button
                type="button"
                aria-label="下一个匹配项"
                onClick={() => onNavigate?.('next')}
                className="p-1 hover:bg-theme-input rounded text-theme-secondary hover:text-theme-primary transition-colors cursor-pointer"
                title="下一个匹配项 (Enter)"
              >
                <svg
                  className="w-3 h-3"
                  fill="none"
                  stroke="currentColor"
                  viewBox="0 0 24 24"
                  aria-hidden="true"
                >
                  <path
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    strokeWidth="2.5"
                    d="M19 9l-7 7-7-7"
                  />
                </svg>
              </button>
            </div>
          </div>
        )}
      </div>

      <div className="relative group mb-4">
        <div
          className={`relative flex items-center bg-theme-input border transition-all rounded overflow-hidden ${
            !isRegexValid
              ? 'border-theme-danger/50'
              : inputValue
                ? 'border-theme-accent/50'
                : 'border-transparent'
          }`}
        >
          <input
            ref={inputRef}
            type="text"
            value={inputValue}
            onChange={(e) => setInputValue(e.target.value)}
            onKeyDown={handleKeyDown}
            onFocus={() => searchHistory.length > 0 && setShowHistory(true)}
            placeholder={config.regex ? '输入正则表达式...' : '搜索日志...'}
            aria-label="搜索日志"
            className="w-full bg-transparent text-theme-primary text-xs px-2 py-1.5 focus:outline-none pr-28"
          />

          <div className="absolute right-1 flex items-center space-x-0.5">
            {inputValue && (
              <button
                type="button"
                aria-label="清除搜索"
                onClick={clearSearch}
                className="w-5 h-5 flex items-center justify-center text-theme-muted hover:text-theme-primary cursor-pointer"
                title="清除"
              >
                <svg
                  className="w-3 h-3"
                  fill="none"
                  stroke="currentColor"
                  viewBox="0 0 24 24"
                  aria-hidden="true"
                >
                  <path strokeWidth="3" d="M6 18L18 6M6 6l12 12" />
                </svg>
              </button>
            )}
            {searchHistory.length > 0 && (
              <button
                type="button"
                aria-label="搜索历史"
                aria-expanded={showHistory}
                onClick={() => setShowHistory(!showHistory)}
                className={`w-5 h-5 flex items-center justify-center rounded text-theme-secondary hover:text-theme-primary cursor-pointer transition-colors ${showHistory ? 'text-theme-accent-text' : ''}`}
                title="搜索历史"
              >
                <svg
                  className="w-3.5 h-3.5"
                  fill="none"
                  stroke="currentColor"
                  viewBox="0 0 24 24"
                  aria-hidden="true"
                >
                  <path
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    strokeWidth="2"
                    d="M12 8v4l3 3m6-3a9 9 0 11-18 0 9 9 0 0118 0z"
                  />
                </svg>
              </button>
            )}
            <button
              type="button"
              aria-label="区分大小写"
              aria-pressed={Boolean(config.caseSensitive)}
              onClick={() => setConfig((prev) => ({ ...prev, caseSensitive: !prev.caseSensitive }))}
              className={`w-6 h-6 flex items-center justify-center rounded text-[11px] transition-colors cursor-pointer ${config.caseSensitive ? 'bg-theme-accent-strong text-white shadow-inner' : 'text-theme-secondary hover:bg-theme-hover'}`}
              title="区分大小写 (Alt+C)"
            >
              Aa
            </button>
            <button
              type="button"
              aria-label="全字匹配"
              aria-pressed={Boolean(config.wholeWord)}
              onClick={() => setConfig((prev) => ({ ...prev, wholeWord: !prev.wholeWord }))}
              className={`w-6 h-6 flex items-center justify-center rounded text-[11px] transition-colors cursor-pointer ${config.wholeWord ? 'bg-theme-accent-strong text-white shadow-inner' : 'text-theme-secondary hover:bg-theme-hover'}`}
              title="全字匹配 (Alt+W)"
            >
              <svg
                className="w-3.5 h-3.5"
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
              aria-label="使用正则表达式"
              aria-pressed={Boolean(config.regex)}
              onClick={() => setConfig((prev) => ({ ...prev, regex: !prev.regex }))}
              className={`w-6 h-6 flex items-center justify-center rounded text-[11px] transition-colors cursor-pointer ${config.regex ? 'bg-theme-accent-strong text-white shadow-inner' : 'text-theme-secondary hover:bg-theme-hover'}`}
              title="使用正则表达式 (Alt+R)"
            >
              .*
            </button>
            <button
              type="button"
              aria-label="搜索折叠行"
              aria-pressed={Boolean(config.includeHidden)}
              onClick={() => setConfig((prev) => ({ ...prev, includeHidden: !prev.includeHidden }))}
              className={`w-6 h-6 flex items-center justify-center rounded text-[11px] transition-colors cursor-pointer ${config.includeHidden ? 'bg-theme-accent-strong text-white shadow-inner' : 'text-theme-secondary hover:bg-theme-hover'}`}
              title="搜索折叠行（开启后搜索折叠隐藏文本）"
            >
              <FoldVertical size={13} aria-hidden="true" />
            </button>
          </div>
        </div>

        {/* Search History Dropdown */}
        {showHistory && searchHistory.length > 0 && (
          <div
            ref={historyRef}
            className="absolute top-full left-0 right-0 mt-1 bg-theme-elevated border border-theme-subtle rounded-lg shadow-xl z-50 max-h-60 overflow-y-auto custom-scrollbar"
          >
            <div className="flex items-center justify-between px-3 py-2 border-b border-theme-subtle">
              <span className="text-[11px] text-theme-muted uppercase font-bold">搜索历史</span>
              <button
                type="button"
                onClick={() => clearHistory()}
                className="text-[11px] text-theme-muted hover:text-theme-danger cursor-pointer transition-colors"
              >
                清空
              </button>
            </div>
            <div className="py-1">
              {searchHistory.map((item, index) => (
                <div
                  key={index}
                  role="button"
                  tabIndex={0}
                  className="flex items-center justify-between px-3 py-2 hover:bg-theme-input cursor-pointer group"
                  onClick={() => handleHistoryClick(item)}
                  onKeyDown={(e) => handleActivationKey(e, () => handleHistoryClick(item))}
                >
                  <div className="flex items-center gap-2 flex-1 min-w-0">
                    <span className="text-[11px] text-theme-secondary truncate font-mono">
                      {item.query}
                    </span>
                    <div className="flex gap-1 shrink-0">
                      {item.config.regex && (
                        <span className="text-[11px] px-1 bg-theme-accent/20 text-theme-accent-text rounded">
                          .*
                        </span>
                      )}
                      {item.config.caseSensitive && (
                        <span className="text-[11px] px-1 bg-theme-accent/20 text-theme-accent-text rounded">
                          Aa
                        </span>
                      )}
                    </div>
                  </div>
                  <div className="flex items-center gap-2 shrink-0">
                    <span className="text-[11px] text-theme-muted">
                      {formatTimestamp(item.timestamp)}
                    </span>
                    <button
                      type="button"
                      aria-label="删除该搜索历史"
                      title="删除该搜索历史"
                      onClick={(e) => {
                        e.stopPropagation();
                        removeFromHistory(index);
                      }}
                      className="opacity-0 group-hover:opacity-100 focus-visible:opacity-100 w-4 h-4 flex items-center justify-center text-theme-muted hover:text-theme-danger transition-all"
                    >
                      <svg
                        className="w-3 h-3"
                        fill="none"
                        stroke="currentColor"
                        viewBox="0 0 24 24"
                        aria-hidden="true"
                      >
                        <path
                          strokeLinecap="round"
                          strokeLinejoin="round"
                          strokeWidth="2"
                          d="M6 18L18 6M6 6l12 12"
                        />
                      </svg>
                    </button>
                  </div>
                </div>
              ))}
            </div>
          </div>
        )}

        {!isRegexValid && (
          <div className="absolute -bottom-4 left-0 text-[11px] text-theme-danger">
            无效的正则表达式
          </div>
        )}
      </div>

      {matchCount === 0 && (
        <div className="flex-1 overflow-y-auto custom-scrollbar">
          <div className="text-[11px] opacity-40 uppercase font-bold mb-3 tracking-tighter">
            搜索技巧
          </div>
          <div className="space-y-4">
            <div className="group">
              <div className="flex items-center text-[12px] text-theme-accent-text font-bold mb-1">
                <svg
                  className="w-3 h-3 mr-1.5"
                  fill="none"
                  stroke="currentColor"
                  viewBox="0 0 24 24"
                >
                  <path d="M13 10V3L4 14h7v7l9-11h-7z" strokeWidth="2" />
                </svg>
                快捷键支持
              </div>
              <div className="text-[11px] text-theme-muted leading-relaxed px-4.5 space-y-1">
                <p>
                  按{' '}
                  <kbd className="bg-theme-elevated px-1 rounded border border-theme-subtle font-mono text-theme-primary">
                    Enter
                  </kbd>{' '}
                  跳转到下一个。使用{' '}
                  <kbd className="bg-theme-elevated px-1 rounded border border-theme-subtle font-mono text-theme-primary">
                    Shift+Enter
                  </kbd>{' '}
                  跳转到上一个。
                </p>
                <p>
                  使用{' '}
                  <kbd className="bg-theme-elevated px-1 rounded border border-theme-subtle font-mono text-theme-primary">
                    Alt + C/W/R
                  </kbd>{' '}
                  快速切换搜索选项。
                </p>
              </div>
            </div>

            <div className="group">
              <div className="flex items-center text-[12px] text-theme-warning font-bold mb-1">
                <svg className="w-3 h-3 mr-1.5" fill="currentColor" viewBox="0 0 24 24">
                  <path d="M12 2L2 7l10 5 10-5-10-5z" />
                </svg>
                全局高亮
              </div>
              <p className="text-[11px] text-theme-muted leading-relaxed px-4.5">
                匹配项将在所有日志中以黄色突出显示，包括过滤后的视图。非持久性。
              </p>
            </div>

            <div className="p-3 bg-theme-accent/5 border border-theme-accent/10 rounded-lg">
              <p className="text-[11px] text-theme-accent-text italic flex items-start">
                <svg
                  className="w-3 h-3 mr-1.5 mt-0.5 shrink-0"
                  fill="none"
                  stroke="currentColor"
                  viewBox="0 0 24 24"
                >
                  <path
                    strokeWidth="2.5"
                    d="M13 16h-1v-4h-1m1-4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z"
                  />
                </svg>
                从图层面板使用"高亮图层"可创建永久的多颜色规则。
              </p>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
