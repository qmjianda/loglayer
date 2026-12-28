import { THEME_PRESETS } from './theme/presets';

export const DARK_THEME = {
  background: {
    primary: '#0d0d0d',
    secondary: '#1e1e1e',
    tertiary: '#252526',
    elevated: '#2d2d2d',
  },
  foreground: {
    primary: '#e5e5e5',
    secondary: '#a1a1a1',
    muted: '#a3a9b3',
  },
  border: {
    default: '#444444',
    subtle: '#333333',
  },
  color: {
    primary: '#3b82f6',
    success: '#22c55e',
    warning: '#f59e0b',
    error: '#ef4444',
    info: '#3b82f6',
  },
  input: {
    background: '#3c3c3c',
    hover: '#2a2d2e',
    active: '#37373d',
  },
};

export const LIGHT_THEME = {
  background: {
    primary: '#f8fafc',
    secondary: '#ffffff',
    tertiary: '#f1f5f9',
    elevated: '#e2e8f0',
  },
  foreground: {
    primary: '#0f172a',
    secondary: '#334155',
    muted: '#475569',
  },
  border: {
    default: '#cbd5e1',
    subtle: '#e2e8f0',
  },
  color: {
    primary: '#1d4ed8',
    success: '#166534',
    warning: '#92400e',
    error: '#b91c1c',
    info: '#1d4ed8',
  },
  input: {
    background: '#f1f5f9',
    hover: '#e2e8f0',
    active: '#cbd5e1',
  },
};

export const LOG_VIEWER_COLORS = {
  DARK: {
    BACKGROUND: '#1e1e1e',
    GUTTER: '#1e1e1e',
    GUTTER_TEXT: '#8a8a8a',
    HIGHLIGHT_LINE: 'rgba(34, 211, 238, 0.15)',
    BOOKMARK_BACKGROUND: 'rgba(245, 158, 11, 0.08)',
    BOOKMARK_INDICATOR: '#fbbf24',
    SELECTION: 'rgba(245, 158, 11, 0.45)',
    TEXT: '#d4d4d4',
    RULER: '#252526',
    SEARCH_HIGHLIGHT: '#facc15',
    LAYER_HIGHLIGHT: '#3b82f6',
    CURRENT_LINE: '#60a5fa',
    FOLD_CONTEXT_BACKGROUND: '#181b20',
    FOLD_CONTEXT_TEXT: '#9aa3ae',
    FOLD_PLACEHOLDER_BACKGROUND: '#16181d',
    FOLD_PLACEHOLDER_TEXT: '#a1a1a1',
    FOLD_CONTROL: '#9aa3ae',
    FOLD_BADGE_BACKGROUND: '#242a33',
    FOLD_BADGE_TEXT: '#d4d4d4',
  },
  LIGHT: {
    BACKGROUND: '#ffffff',
    GUTTER: '#f3f3f3',
    GUTTER_TEXT: '#6e6e6e',
    HIGHLIGHT_LINE: 'rgba(6, 182, 212, 0.15)',
    BOOKMARK_BACKGROUND: 'rgba(245, 158, 11, 0.08)',
    BOOKMARK_INDICATOR: '#d97706',
    SELECTION: 'rgba(180, 120, 0, 0.35)',
    TEXT: '#1f2937',
    RULER: '#e5e5e5',
    SEARCH_HIGHLIGHT: '#eab308',
    LAYER_HIGHLIGHT: '#2563eb',
    CURRENT_LINE: '#3b82f6',
    FOLD_CONTEXT_BACKGROUND: '#f1f5f9',
    FOLD_CONTEXT_TEXT: '#475569',
    FOLD_PLACEHOLDER_BACKGROUND: '#eef2f7',
    FOLD_PLACEHOLDER_TEXT: '#334155',
    FOLD_CONTROL: '#526074',
    FOLD_BADGE_BACKGROUND: '#e2e8f0',
    FOLD_BADGE_TEXT: '#0f172a',
  },
};

export const FILE_ICON_COLORS = {
  gitignore: '#f1502f',
  json: '#facc15',
  js: '#f7df1e',
  sh: '#4caf50',
  py: '#3776ab',
  md: '#007acc',
  ts: '#3178c6',
  tsconfig: '#3178c6',
  vite: '#bd34fe',
  folder: '#858585',
  default: '#858585',
};

export type ThemeMode = 'dark' | 'light' | 'monokai' | 'dracula' | 'nord' | 'githubDark';

export interface Theme {
  id: ThemeMode;
  name: string;
  colors: typeof DARK_THEME;
  logViewer: typeof LOG_VIEWER_COLORS.DARK;
}

const THEMES: Theme[] = [
  { id: 'dark', name: 'Dark', colors: DARK_THEME, logViewer: LOG_VIEWER_COLORS.DARK },
  { id: 'light', name: 'Light', colors: LIGHT_THEME, logViewer: LOG_VIEWER_COLORS.LIGHT },
  {
    id: 'monokai',
    name: 'Monokai',
    colors: THEME_PRESETS.monokai.colors,
    logViewer: THEME_PRESETS.monokai.logViewer,
  },
  {
    id: 'dracula',
    name: 'Dracula',
    colors: THEME_PRESETS.dracula.colors,
    logViewer: THEME_PRESETS.dracula.logViewer,
  },
  {
    id: 'nord',
    name: 'Nord',
    colors: THEME_PRESETS.nord.colors,
    logViewer: THEME_PRESETS.nord.logViewer,
  },
  {
    id: 'githubDark',
    name: 'GitHub Dark',
    colors: THEME_PRESETS.githubDark.colors,
    logViewer: THEME_PRESETS.githubDark.logViewer,
  },
];

const themesById: Record<ThemeMode, Theme> = THEMES.reduce(
  (acc, theme) => {
    acc[theme.id] = theme;
    return acc;
  },
  {} as Record<ThemeMode, Theme>,
);

export function getThemeColors(mode: ThemeMode): typeof DARK_THEME {
  return themesById[mode]?.colors || DARK_THEME;
}

export function getLogViewerColors(mode: ThemeMode): typeof LOG_VIEWER_COLORS.DARK {
  return themesById[mode]?.logViewer || LOG_VIEWER_COLORS.DARK;
}

export function getTheme(mode: ThemeMode): Theme {
  return themesById[mode] || themesById.dark;
}

export function getAllThemes(): Theme[] {
  return THEMES;
}

export function getThemeById(id: ThemeMode): Theme | undefined {
  return themesById[id];
}

export function isValidTheme(id: string): id is ThemeMode {
  return id in themesById;
}

export function setCssVariables(theme: Theme): void {
  const root = document.documentElement;

  root.style.setProperty('--bg-primary', theme.colors.background.primary);
  root.style.setProperty('--bg-secondary', theme.colors.background.secondary);
  root.style.setProperty('--bg-tertiary', theme.colors.background.tertiary);
  root.style.setProperty('--bg-elevated', theme.colors.background.elevated);

  root.style.setProperty('--fg-primary', theme.colors.foreground.primary);
  root.style.setProperty('--fg-secondary', theme.colors.foreground.secondary);
  root.style.setProperty('--fg-muted', theme.colors.foreground.muted);

  root.style.setProperty('--border-default', theme.colors.border.default);
  root.style.setProperty('--border-subtle', theme.colors.border.subtle);

  root.style.setProperty('--color-primary', theme.colors.color.primary);
  root.style.setProperty('--color-success', theme.colors.color.success);
  root.style.setProperty('--color-warning', theme.colors.color.warning);
  root.style.setProperty('--color-error', theme.colors.color.error);
  root.style.setProperty('--color-info', theme.colors.color.info);

  root.style.setProperty('--input-background', theme.colors.input.background);
  root.style.setProperty('--input-hover', theme.colors.input.hover);
  root.style.setProperty('--input-active', theme.colors.input.active);

  root.style.setProperty('--log-bg', theme.logViewer.BACKGROUND);
  root.style.setProperty('--log-gutter', theme.logViewer.GUTTER);
  root.style.setProperty('--log-text', theme.logViewer.TEXT);
  root.style.setProperty('--log-selection', theme.logViewer.SELECTION);
  root.style.setProperty('--log-highlight', theme.logViewer.HIGHLIGHT_LINE);
  root.style.setProperty('--log-search', theme.logViewer.SEARCH_HIGHLIGHT);
  root.style.setProperty('--log-layer', theme.logViewer.LAYER_HIGHLIGHT);
  root.style.setProperty('--log-current-line', theme.logViewer.CURRENT_LINE);
  root.style.setProperty('--log-bookmark', theme.logViewer.BOOKMARK_INDICATOR);
}
