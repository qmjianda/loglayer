import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { DARK_THEME, LIGHT_THEME, LOG_VIEWER_COLORS } from '../theme';
import { THEME_PRESETS } from '../theme/presets';

const here = path.dirname(fileURLToPath(import.meta.url));
const srcRoot = path.resolve(here, '..');
const indexCssPath = path.resolve(here, '../index.css');
const indexHtmlPath = path.resolve(here, '../../index.html');

const css = fs.readFileSync(indexCssPath, 'utf8');
const html = fs.readFileSync(indexHtmlPath, 'utf8');

function parseDeclarations(block: string): Record<string, string> {
  const result: Record<string, string> = {};
  for (const match of block.matchAll(/--([\w-]+)\s*:\s*([^;]+);/g)) {
    result[`--${match[1]}`] = match[2].trim();
  }
  return result;
}

function parseCssVariables() {
  const darkBlock = css.match(/:root\s*\{([\s\S]*?)\}/)?.[1] ?? '';
  const lightBlock = css.match(/\[data-theme="light"\]\s*\{([\s\S]*?)\}/)?.[1] ?? '';
  const dark = parseDeclarations(darkBlock);
  const light = { ...dark, ...parseDeclarations(lightBlock) };
  return { dark, light };
}

function parseThemeTokens(): Record<string, string> {
  const block = css.match(/@theme\s+inline\s*\{([\s\S]*?)\}/)?.[1] ?? '';
  const tokens: Record<string, string> = {};
  for (const match of block.matchAll(/--color-([\w-]+)\s*:\s*([^;]+);/g)) {
    tokens[match[1]] = match[2].trim();
  }
  return tokens;
}

function collectSourceFiles(dir: string): string[] {
  const files: string[] = [];
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      files.push(...collectSourceFiles(full));
    } else if (/\.(tsx?|jsx?)$/.test(entry.name) && !/\.(test|spec)\./.test(entry.name)) {
      files.push(full);
    }
  }
  return files;
}

const sourceText = collectSourceFiles(srcRoot)
  .map((file) => fs.readFileSync(file, 'utf8'))
  .join('\n');

const CUSTOM_LEGACY_COLOR_TOKENS = new Set([
  'primary',
  'secondary',
  'tertiary',
  'elevated',
  'input',
  'hover',
  'active',
  'muted',
  'default',
  'subtle',
  'header',
  'primary-color',
  'surface',
  'accent',
  'success',
  'warning',
  'error',
  'info',
  'dark-1',
  'dark-2',
  'dark-3',
]);

function parseHexToRgb(hex: string): [number, number, number] {
  const normalized = hex.trim().replace(/^#/, '');
  const expanded =
    normalized.length === 3
      ? normalized
          .split('')
          .map((ch) => ch + ch)
          .join('')
      : normalized;
  if (!/^[0-9a-fA-F]{6}$/.test(expanded)) {
    throw new Error(`Unsupported color value: ${hex}`);
  }
  return [0, 2, 4].map((index) => parseInt(expanded.slice(index, index + 2), 16)) as [
    number,
    number,
    number,
  ];
}

function relativeLuminance(hex: string): number {
  const channels = parseHexToRgb(hex).map((value) => {
    const channel = value / 255;
    return channel <= 0.03928 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * channels[0] + 0.7152 * channels[1] + 0.0722 * channels[2];
}

function contrastRatio(foreground: string, background: string): number {
  const fg = relativeLuminance(foreground);
  const bg = relativeLuminance(background);
  const [lighter, darker] = fg >= bg ? [fg, bg] : [bg, fg];
  return (lighter + 0.05) / (darker + 0.05);
}

describe('设计系统基础契约', () => {
  it('所有源码使用的 theme-* 语义类都在 @theme inline Token 中声明', () => {
    const themeTokens = parseThemeTokens();
    const usedThemeTokens = new Set<string>();
    for (const match of sourceText.matchAll(
      /(?<![\w-])(?:bg|text|border|ring|fill|stroke)-theme-([a-z-]+)/g,
    )) {
      usedThemeTokens.add(`theme-${match[1]}`);
    }

    expect(usedThemeTokens.size).toBeGreaterThan(0);
    const missing = [...usedThemeTokens].filter((token) => !(token in themeTokens));
    expect(missing).toEqual([]);
  });

  it('不存在未迁移的变体前缀自定义遗留颜色类', () => {
    const themeTokens = parseThemeTokens();
    const unresolved = new Set<string>();
    for (const match of sourceText.matchAll(
      /(?:hover|focus|focus-visible|active|disabled|group-hover|peer-focus-visible|placeholder|sm|md|lg|xl|dark):(?:bg|text|border|ring|fill|stroke)-([a-z][a-z0-9-]*)/g,
    )) {
      const token = match[1];
      if (token.startsWith('theme-')) {
        if (!(token in themeTokens)) unresolved.add(match[0]);
      } else if (CUSTOM_LEGACY_COLOR_TOKENS.has(token)) {
        unresolved.add(match[0]);
      }
    }
    expect([...unresolved].sort()).toEqual([]);
  });

  it('普通遗留自定义颜色类要么走 Token 要么有显式样式定义', () => {
    const themeTokens = parseThemeTokens();
    const definedClassNames = new Set(
      [...css.matchAll(/\.([A-Za-z][\w-]*)\s*(?=[{:,.])/g)].map((match) => match[1]),
    );
    const unresolved = new Set<string>();
    for (const match of sourceText.matchAll(
      /(?<![\w:-])(?:bg|text|border|ring|fill|stroke)-([a-z][a-z0-9-]*)(?:\/[0-9]+)?/g,
    )) {
      const token = match[1];
      const fullClass = `${
        match[0].startsWith('bg-')
          ? 'bg'
          : match[0].startsWith('text-')
            ? 'text'
            : match[0].startsWith('border-')
              ? 'border'
              : match[0].startsWith('ring-')
                ? 'ring'
                : match[0].startsWith('fill-')
                  ? 'fill'
                  : 'stroke'
      }-${token}`;
      if (token.startsWith('theme-')) {
        if (!(token in themeTokens)) unresolved.add(fullClass);
      } else if (CUSTOM_LEGACY_COLOR_TOKENS.has(token)) {
        if (!definedClassNames.has(fullClass)) unresolved.add(fullClass);
      }
    }
    expect([...unresolved].sort()).toEqual([]);
  });

  it('深色与浅色主题核心文本对比度达到 WCAG AA 4.5:1', () => {
    const { dark, light } = parseCssVariables();
    for (const [name, vars] of [
      ['dark', dark],
      ['light', light],
    ] as const) {
      for (const surface of ['--bg-primary', '--bg-secondary', '--bg-elevated']) {
        expect(
          contrastRatio(vars['--fg-muted'], vars[surface]),
          `${name} --fg-muted on ${surface}`,
        ).toBeGreaterThanOrEqual(4.5);
      }
    }

    for (const token of [
      '--color-primary',
      '--color-success',
      '--color-warning',
      '--color-error',
      '--color-info',
    ]) {
      for (const surface of ['--bg-primary', '--bg-secondary', '--bg-elevated']) {
        expect(
          contrastRatio(light[token], light[surface]),
          `light ${token} on ${surface}`,
        ).toBeGreaterThanOrEqual(4.5);
      }
    }
  });

  it('日志查看器行号对比度达到 4.5:1', () => {
    expect(
      contrastRatio(LOG_VIEWER_COLORS.DARK.GUTTER_TEXT, LOG_VIEWER_COLORS.DARK.BACKGROUND),
    ).toBeGreaterThanOrEqual(4.5);
    expect(
      contrastRatio(LOG_VIEWER_COLORS.LIGHT.GUTTER_TEXT, LOG_VIEWER_COLORS.LIGHT.BACKGROUND),
    ).toBeGreaterThanOrEqual(4.5);
  });

  it('折叠上下文、占位行与控件达到可读性对比度', () => {
    for (const [name, colors] of [
      ['dark', LOG_VIEWER_COLORS.DARK],
      ['light', LOG_VIEWER_COLORS.LIGHT],
    ] as const) {
      expect(
        contrastRatio(colors.FOLD_CONTEXT_TEXT, colors.FOLD_CONTEXT_BACKGROUND),
        `${name} context text`,
      ).toBeGreaterThanOrEqual(4.5);
      expect(
        contrastRatio(colors.FOLD_PLACEHOLDER_TEXT, colors.FOLD_PLACEHOLDER_BACKGROUND),
        `${name} placeholder text`,
      ).toBeGreaterThanOrEqual(4.5);
      expect(
        contrastRatio(colors.FOLD_CONTROL, colors.GUTTER),
        `${name} fold control`,
      ).toBeGreaterThanOrEqual(4.5);
      expect(
        contrastRatio(colors.FOLD_BADGE_TEXT, colors.FOLD_BADGE_BACKGROUND),
        `${name} fold badge`,
      ).toBeGreaterThanOrEqual(4.5);
    }
  });

  it('所有主题预设都定义了折叠语义颜色 Token', () => {
    const requiredKeys = [
      'FOLD_CONTEXT_BACKGROUND',
      'FOLD_CONTEXT_TEXT',
      'FOLD_PLACEHOLDER_BACKGROUND',
      'FOLD_PLACEHOLDER_TEXT',
      'FOLD_CONTROL',
      'FOLD_BADGE_BACKGROUND',
      'FOLD_BADGE_TEXT',
    ] as const;
    const presetIds = Object.keys(THEME_PRESETS);
    expect(presetIds.length).toBeGreaterThan(0);
    for (const presetId of presetIds) {
      const logViewer = THEME_PRESETS[presetId].logViewer as Record<string, unknown>;
      for (const key of requiredKeys) {
        expect(typeof logViewer[key], `${presetId}.${key}`).toBe('string');
      }
    }
  });

  it('CSS 主题变量与 theme.ts 的明暗基础 Token 一致', () => {
    const { dark, light } = parseCssVariables();

    const expectThemeSync = (
      vars: Record<string, string>,
      theme: typeof DARK_THEME,
      label: string,
    ) => {
      const pairs: Array<[string, string]> = [
        ['--bg-primary', theme.background.primary],
        ['--bg-secondary', theme.background.secondary],
        ['--bg-tertiary', theme.background.tertiary],
        ['--bg-elevated', theme.background.elevated],
        ['--fg-primary', theme.foreground.primary],
        ['--fg-secondary', theme.foreground.secondary],
        ['--fg-muted', theme.foreground.muted],
        ['--border-default', theme.border.default],
        ['--border-subtle', theme.border.subtle],
        ['--color-primary', theme.color.primary],
        ['--color-success', theme.color.success],
        ['--color-warning', theme.color.warning],
        ['--color-error', theme.color.error],
        ['--color-info', theme.color.info],
        ['--input-bg', theme.input.background],
        ['--hover-bg', theme.input.hover],
        ['--active-bg', theme.input.active],
      ];
      for (const [cssVar, tsValue] of pairs) {
        expect(vars[cssVar]?.toLowerCase(), `${label} ${cssVar}`).toBe(tsValue.toLowerCase());
      }
    };

    expectThemeSync(dark, DARK_THEME, 'dark');
    expectThemeSync(light, LIGHT_THEME, 'light');
  });

  it('index.html 声明中文语言', () => {
    expect(html).toMatch(/<html[^>]*\blang=["']zh-CN["']/);
  });

  it('全局可点击按钮与 role=button 使用 pointer 光标，禁用态为 not-allowed', () => {
    const pointerRule = css.match(/button:not\(:disabled\)[^{]*\{[^}]*cursor\s*:\s*pointer\s*;/s);
    const disabledRule = css.match(/button:disabled[^{]*\{[^}]*cursor\s*:\s*not-allowed\s*;/s);
    expect(pointerRule, '缺少可点击按钮 pointer 光标基础规则').toBeTruthy();
    expect(disabledRule, '缺少禁用按钮 not-allowed 光标基础规则').toBeTruthy();
  });
});
