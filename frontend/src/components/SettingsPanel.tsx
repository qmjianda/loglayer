import { useState } from 'react';
import * as Dialog from '@radix-ui/react-dialog';
import {
  FileText,
  Keyboard,
  Monitor,
  Moon,
  Palette,
  Search,
  SlidersHorizontal,
  Sun,
  X,
} from 'lucide-react';
import { useSettings, AppSettings } from '../hooks/useSettings';
import { useDialogFocusReturn } from '../hooks/useDialogFocusReturn';
import { clearCache, setCacheConfig, setWorkerConfig } from '../bridge_client';
import { showToast } from './common/Toast';

interface SettingsPanelProps {
  isOpen: boolean;
  onClose: () => void;
  onOpenShortcuts?: () => void;
}

type SettingsTab = 'appearance' | 'viewer' | 'search' | 'advanced';

export const SettingsPanel: React.FC<SettingsPanelProps> = ({
  isOpen,
  onClose,
  onOpenShortcuts,
}) => {
  const { settings: globalSettings, updateSetting: globalUpdate, resetToDefault } = useSettings();
  const { captureReturnFocus, handleCloseAutoFocus } = useDialogFocusReturn();
  const [activeTab, setActiveTab] = useState<SettingsTab>('appearance');
  const [localSettings, setLocalSettings] = useState<AppSettings | null>(null);
  const hasChanges = localSettings !== null;

  const currentSettings = localSettings ?? globalSettings;

  const handleChange = <K extends keyof AppSettings>(key: K, value: AppSettings[K]) => {
    setLocalSettings((prev) => ({ ...(prev ?? globalSettings), [key]: value }));
  };

  const saveSettings = () => {
    if (localSettings) {
      (
        Object.entries(localSettings) as [keyof AppSettings, AppSettings[keyof AppSettings]][]
      ).forEach(([key, value]) => globalUpdate(key, value));
      setCacheConfig(localSettings.cacheSizeMB);
      setWorkerConfig(localSettings.maxWorkers);
      setLocalSettings(null);
    }
    showToast('设置已保存', 'success');
    onClose();
  };

  const handleClearCache = async () => {
    await clearCache();
    setLocalSettings(null);
    showToast('缓存已清空', 'success', { description: '工作区配置和已打开文件不受影响' });
  };

  const cancel = () => {
    setLocalSettings(null);
    onClose();
  };

  const handleResetToDefault = () => {
    resetToDefault();
    setLocalSettings(null);
    showToast('已恢复默认设置', 'success');
  };

  const tabs: { id: SettingsTab; label: string; icon: React.ReactNode }[] = [
    { id: 'appearance', label: '外观', icon: <Palette size={14} /> },
    { id: 'viewer', label: '查看器', icon: <FileText size={14} /> },
    { id: 'search', label: '搜索', icon: <Search size={14} /> },
    { id: 'advanced', label: '高级', icon: <SlidersHorizontal size={14} /> },
  ];

  if (!isOpen) return null;

  return (
    <Dialog.Root
      open={isOpen}
      onOpenChange={(open) => {
        if (!open) cancel();
      }}
    >
      <Dialog.Portal>
        <Dialog.Overlay className="fixed inset-0 z-[100] bg-black/50" />
        <Dialog.Content
          aria-modal="true"
          className="fixed left-1/2 top-1/2 z-[100] flex h-[550px] max-h-[calc(100vh-2rem)] w-[720px] max-w-[calc(100vw-2rem)] -translate-x-1/2 -translate-y-1/2 flex-col overflow-hidden rounded-lg border border-theme-default bg-theme-surface shadow-2xl focus:outline-none text-theme-primary"
          data-testid="settings-panel"
          onOpenAutoFocus={captureReturnFocus}
          onCloseAutoFocus={handleCloseAutoFocus}
        >
          <Dialog.Description className="sr-only">
            调整界面外观、查看器、搜索与高级设置
          </Dialog.Description>
          <div className="flex items-center justify-between px-4 py-3 border-b border-theme-subtle shrink-0">
            <Dialog.Title asChild>
              <h2 className="text-sm font-semibold text-theme-primary">设置</h2>
            </Dialog.Title>
            <div className="flex items-center gap-2">
              {hasChanges && <span className="text-xs text-theme-warning">有未保存的更改</span>}
              <Dialog.Close asChild>
                <button
                  className="p-1 rounded text-theme-muted hover:text-theme-primary hover:bg-theme-hover transition-colors"
                  aria-label="关闭设置"
                >
                  <X size={16} />
                </button>
              </Dialog.Close>
            </div>
          </div>

          <div className="flex flex-1 overflow-hidden">
            <div className="w-40 border-r border-theme-subtle p-2 shrink-0 bg-theme-base/40">
              {tabs.map((tab) => (
                <button
                  key={tab.id}
                  onClick={() => setActiveTab(tab.id)}
                  className={`w-full text-left px-3 py-2 text-sm rounded flex items-center gap-2 transition-colors cursor-pointer ${
                    activeTab === tab.id
                      ? 'bg-theme-accent-strong text-white'
                      : 'text-theme-secondary hover:bg-theme-hover hover:text-theme-primary'
                  }`}
                >
                  <span aria-hidden="true">{tab.icon}</span>
                  <span>{tab.label}</span>
                </button>
              ))}
            </div>

            <div className="flex-1 overflow-y-auto custom-scrollbar p-4">
              {activeTab === 'appearance' && (
                <div className="space-y-6">
                  <Section title="主题">
                    <div className="flex gap-2">
                      {(
                        [
                          { id: 'dark', label: '深色', icon: <Moon size={18} /> },
                          { id: 'light', label: '浅色', icon: <Sun size={18} /> },
                          { id: 'system', label: '跟随系统', icon: <Monitor size={18} /> },
                        ] as const
                      ).map((theme) => (
                        <button
                          key={theme.id}
                          onClick={() => handleChange('theme', theme.id)}
                          className={`px-4 py-3 text-sm rounded border flex-1 cursor-pointer transition-colors ${
                            currentSettings.theme === theme.id
                              ? 'border-theme-accent bg-theme-accent/10 text-theme-primary'
                              : 'border-theme-default text-theme-secondary hover:border-theme-accent-text'
                          }`}
                        >
                          <div className="flex flex-col items-center gap-1">
                            <span aria-hidden="true">{theme.icon}</span>
                            <span>{theme.label}</span>
                          </div>
                        </button>
                      ))}
                    </div>
                  </Section>

                  <Section title="字体">
                    <NumberInput
                      label="字体大小"
                      value={currentSettings.fontSize}
                      min={10}
                      max={24}
                      unit="px"
                      onChange={(v) => handleChange('fontSize', v)}
                    />
                    <NumberInput
                      label="行高"
                      value={currentSettings.lineHeight}
                      min={14}
                      max={40}
                      unit="px"
                      onChange={(v) => handleChange('lineHeight', v)}
                    />
                  </Section>

                  <Section title="显示">
                    <Toggle
                      label="显示行号"
                      description="在左侧显示行号"
                      checked={currentSettings.showLineNumbers}
                      onChange={(v) => handleChange('showLineNumbers', v)}
                    />
                    <Toggle
                      label="显示虚拟行号"
                      description="过滤时在物理行号旁显示过滤序号"
                      checked={currentSettings.showVirtualLineNumbers}
                      onChange={(v) => handleChange('showVirtualLineNumbers', v)}
                    />
                    <Toggle
                      label="显示标尺"
                      description="显示垂直参考线"
                      checked={currentSettings.showRuler}
                      onChange={(v) => handleChange('showRuler', v)}
                    />
                  </Section>
                </div>
              )}

              {activeTab === 'viewer' && (
                <div className="space-y-6">
                  <Section title="文本显示">
                    <Toggle
                      label="自动换行"
                      description="虚拟滚动暂不支持可变行高，当前不可用"
                      checked={false}
                      disabled
                      onChange={() => undefined}
                    />
                    <Toggle
                      label="显示空白字符"
                      description="显示空格和制表符"
                      checked={currentSettings.showWhitespace}
                      onChange={(v) => handleChange('showWhitespace', v)}
                    />
                  </Section>
                  <p className="text-xs text-theme-muted leading-relaxed">
                    日志视图使用虚拟滚动，屏幕外的行不会渲染。字体大小与行高会立即作用于所有日志面板。
                  </p>
                </div>
              )}

              {activeTab === 'search' && (
                <div className="space-y-6">
                  <Section title="默认搜索选项">
                    <Toggle
                      label="默认使用正则表达式"
                      description="新打开的查找框默认启用正则模式"
                      checked={currentSettings.searchRegexDefault}
                      onChange={(v) => handleChange('searchRegexDefault', v)}
                    />
                    <Toggle
                      label="默认区分大小写"
                      description="新打开的查找框默认大小写敏感"
                      checked={currentSettings.searchCaseSensitiveDefault}
                      onChange={(v) => handleChange('searchCaseSensitiveDefault', v)}
                    />
                  </Section>

                  <Section title="历史记录">
                    <NumberInput
                      label="搜索历史记录数"
                      value={currentSettings.searchHistoryLimit}
                      min={10}
                      max={200}
                      onChange={(v) => handleChange('searchHistoryLimit', v)}
                    />
                  </Section>
                </div>
              )}

              {activeTab === 'advanced' && (
                <div className="space-y-6">
                  <Section title="开发者">
                    <Toggle
                      label="调试模式"
                      description="显示性能监控和详细日志"
                      checked={currentSettings.debugMode}
                      onChange={(v) => handleChange('debugMode', v)}
                    />
                  </Section>

                  <Section title="缓存">
                    <NumberInput
                      label="缓存大小"
                      value={currentSettings.cacheSizeMB}
                      min={128}
                      max={16384}
                      unit="MB"
                      description="行偏移索引缓存上限（LRU 淘汰），最少保留 1 个文件"
                      onChange={(v) => handleChange('cacheSizeMB', v)}
                    />
                    <button
                      onClick={handleClearCache}
                      className="px-4 py-2 text-sm bg-theme-warning-strong hover:brightness-90 text-white rounded cursor-pointer transition-colors"
                    >
                      清空缓存
                    </button>
                  </Section>

                  <Section title="并发">
                    <NumberInput
                      label="并发线程数"
                      value={currentSettings.maxWorkers}
                      min={1}
                      max={32}
                      unit="线程"
                      description="扫描与查询并行线程上限（映射引擎并行预算）"
                      onChange={(v) => handleChange('maxWorkers', v)}
                    />
                  </Section>

                  <Section title="重置">
                    <button
                      onClick={handleResetToDefault}
                      className="px-4 py-2 text-sm bg-theme-danger-strong hover:brightness-90 text-white rounded cursor-pointer transition-colors"
                    >
                      恢复所有默认设置
                    </button>
                  </Section>
                </div>
              )}
            </div>
          </div>

          <div className="flex items-center justify-between gap-2 px-4 py-3 border-t border-theme-subtle shrink-0">
            {onOpenShortcuts ? (
              <button
                onClick={onOpenShortcuts}
                className="flex items-center gap-1.5 px-2 py-1 text-xs text-theme-secondary hover:text-theme-primary hover:bg-theme-hover rounded transition-colors cursor-pointer"
              >
                <Keyboard size={13} />
                键盘快捷键
              </button>
            ) : (
              <span />
            )}
            <div className="flex items-center gap-2">
              <button
                onClick={cancel}
                className="px-4 py-2 text-sm text-theme-secondary hover:text-theme-primary cursor-pointer"
              >
                取消
              </button>
              <button
                onClick={saveSettings}
                className="px-4 py-2 text-sm bg-theme-accent-strong hover:brightness-90 text-white rounded cursor-pointer transition-colors"
              >
                保存
              </button>
            </div>
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
};

const Section: React.FC<{ title: string; children: React.ReactNode }> = ({ title, children }) => (
  <div>
    <h3 className="text-xs font-semibold text-theme-muted uppercase mb-3 tracking-wider">
      {title}
    </h3>
    <div className="space-y-3">{children}</div>
  </div>
);

const Toggle: React.FC<{
  label: string;
  description?: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (v: boolean) => void;
}> = ({ label, description, checked, disabled = false, onChange }) => (
  <label
    className={`flex items-start gap-3 ${disabled ? 'cursor-not-allowed opacity-60' : 'cursor-pointer'}`}
  >
    <input
      type="checkbox"
      checked={checked}
      disabled={disabled}
      onChange={(e) => onChange(e.target.checked)}
      className="mt-1 w-4 h-4 rounded accent-theme-accent disabled:cursor-not-allowed"
    />
    <div>
      <div className="text-sm text-theme-primary">{label}</div>
      {description && <div className="text-xs text-theme-muted">{description}</div>}
    </div>
  </label>
);

const NumberInput: React.FC<{
  label: string;
  value: number;
  min: number;
  max: number;
  unit?: string;
  description?: string;
  onChange: (v: number) => void;
}> = ({ label, value, min, max, unit, description, onChange }) => (
  <div>
    <div className="flex items-center gap-2">
      <span className="text-sm text-theme-primary">{label}</span>
      <input
        type="number"
        value={value}
        min={min}
        max={max}
        aria-label={label}
        onChange={(e) => onChange(Math.min(max, Math.max(min, Number(e.target.value) || min)))}
        className="w-20 bg-theme-base border border-theme-default rounded px-2 py-1 text-sm text-theme-primary"
      />
      {unit && <span className="text-xs text-theme-muted">{unit}</span>}
    </div>
    {description && <div className="text-xs text-theme-muted mt-1">{description}</div>}
  </div>
);
