import { createContext, useContext, useState, useEffect, useCallback, ReactNode } from 'react';
import { STORAGE_KEYS, readJson, writeJson } from '../utils/storage';

export interface AppSettings {
  theme: 'dark' | 'light' | 'system';
  fontSize: number;
  lineHeight: number;
  showLineNumbers: boolean;
  showVirtualLineNumbers: boolean;
  showRuler: boolean;
  searchRegexDefault: boolean;
  searchCaseSensitiveDefault: boolean;
  searchHistoryLimit: number;
  wordWrap: boolean;
  showWhitespace: boolean;
  cacheSizeMB: number;
  debugMode: boolean;
}

export const DEFAULT_SETTINGS: AppSettings = {
  theme: 'dark',
  fontSize: 12,
  lineHeight: 20,
  showLineNumbers: true,
  showVirtualLineNumbers: true,
  showRuler: true,
  searchRegexDefault: false,
  searchCaseSensitiveDefault: false,
  searchHistoryLimit: 50,
  wordWrap: false,
  showWhitespace: false,
  cacheSizeMB: 2048,
  debugMode: false,
};

function normalizeSettings(raw: unknown): Partial<AppSettings> {
  return raw && typeof raw === 'object' && !Array.isArray(raw) ? (raw as Partial<AppSettings>) : {};
}

function getSystemTheme(): 'dark' | 'light' {
  if (typeof window !== 'undefined' && window.matchMedia) {
    return window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
  }
  return 'dark';
}

interface UseSettingsReturn {
  settings: AppSettings;
  resolvedTheme: 'dark' | 'light';
  isLoaded: boolean;
  updateSetting: <K extends keyof AppSettings>(key: K, value: AppSettings[K]) => void;
  resetToDefault: () => void;
}

const SettingsContext = createContext<UseSettingsReturn | null>(null);

interface SettingsProviderProps {
  children: ReactNode;
}

export function SettingsProvider({ children }: SettingsProviderProps) {
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [isLoaded, setIsLoaded] = useState(false);
  const [resolvedTheme, setResolvedTheme] = useState<'dark' | 'light'>('dark');

  useEffect(() => {
    const saved = readJson(STORAGE_KEYS.settings, normalizeSettings, {});
    setSettings({ ...DEFAULT_SETTINGS, ...saved });
    setIsLoaded(true);
  }, []);

  useEffect(() => {
    if (!isLoaded) return;

    const theme = settings.theme === 'system' ? getSystemTheme() : settings.theme;
    setResolvedTheme(theme);
    document.documentElement.setAttribute('data-theme', theme);
    document.documentElement.style.setProperty('--font-size', `${settings.fontSize}px`);
    document.documentElement.style.setProperty('--line-height', `${settings.lineHeight}px`);

    const mediaQuery = window.matchMedia?.('(prefers-color-scheme: dark)');
    if (!mediaQuery) return;
    const handler = () => {
      if (settings.theme === 'system') {
        const newTheme = getSystemTheme();
        setResolvedTheme(newTheme);
        document.documentElement.setAttribute('data-theme', newTheme);
      }
    };
    mediaQuery.addEventListener('change', handler);
    return () => mediaQuery.removeEventListener('change', handler);
  }, [settings.theme, settings.fontSize, settings.lineHeight, isLoaded]);

  const saveSettings = useCallback((newSettings: Partial<AppSettings>) => {
    setSettings((prev) => {
      const updated = { ...prev, ...newSettings };
      writeJson(STORAGE_KEYS.settings, updated);
      return updated;
    });
  }, []);

  const updateSetting = useCallback(
    <K extends keyof AppSettings>(key: K, value: AppSettings[K]) => {
      saveSettings({ [key]: value });
    },
    [saveSettings],
  );

  const resetToDefault = useCallback(() => {
    saveSettings(DEFAULT_SETTINGS);
  }, [saveSettings]);

  return (
    <SettingsContext.Provider
      value={{ settings, resolvedTheme, isLoaded, updateSetting, resetToDefault }}
    >
      {children}
    </SettingsContext.Provider>
  );
}

export function useSettings(): UseSettingsReturn {
  const context = useContext(SettingsContext);
  if (!context) {
    throw new Error('useSettings must be used within a SettingsProvider');
  }
  return context;
}
