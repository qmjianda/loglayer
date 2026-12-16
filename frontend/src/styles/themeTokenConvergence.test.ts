import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const srcRoot = path.resolve(here, '..');
const indexCssPath = path.resolve(here, '../index.css');

const css = fs.readFileSync(indexCssPath, 'utf8');

const PALETTE_COLOR_CLASS_RE =
  /(?<![\w-])(?:[a-z-]+:)*(?:bg|text|border|ring|fill|stroke|divide|outline|shadow|accent|decoration|placeholder|caret|from|to|via)-(?:gray|slate|zinc|neutral|stone|red|orange|amber|yellow|lime|green|emerald|teal|cyan|sky|blue|indigo|violet|purple|fuchsia|pink|rose)-[0-9]{2,3}(?:\/[0-9]+)?/g;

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

describe('浅色主题语义 Token 收敛', () => {
  it('非测试源码不使用硬编码 Tailwind 数值调色板类', () => {
    const offenders: string[] = [];
    for (const file of collectSourceFiles(srcRoot)) {
      const text = fs.readFileSync(file, 'utf8');
      for (const match of text.matchAll(PALETTE_COLOR_CLASS_RE)) {
        offenders.push(`${path.relative(srcRoot, file)}: ${match[0]}`);
      }
    }
    expect(offenders).toEqual([]);
  });

  it('新增语义色变量与 @theme inline Token 已注册', () => {
    const { dark, light } = parseCssVariables();
    const expectedVars = [
      '--color-primary-text',
      '--color-primary-strong',
      '--color-danger',
      '--color-danger-strong',
      '--color-warning-strong',
      '--color-violet',
      '--color-cyan',
      '--color-teal',
    ];
    for (const cssVar of expectedVars) {
      expect(dark[cssVar], `:root ${cssVar}`).toBeDefined();
      expect(light[cssVar], `light ${cssVar}`).toBeDefined();
    }

    const themeTokens = parseThemeTokens();
    for (const token of [
      'theme-accent-strong',
      'theme-accent-text',
      'theme-danger',
      'theme-danger-strong',
      'theme-success',
      'theme-warning',
      'theme-warning-strong',
      'theme-info',
      'theme-error',
      'theme-violet',
      'theme-cyan',
      'theme-teal',
    ]) {
      expect(themeTokens[token], `@theme inline --color-${token}`).toBeDefined();
    }
  });

  it('文本强调色在明暗主题的三种表面上均达到 WCAG AA', () => {
    const { dark, light } = parseCssVariables();
    const textTokens = [
      '--color-primary-text',
      '--color-danger',
      '--color-warning',
      '--color-success',
      '--color-violet',
      '--color-cyan',
      '--color-teal',
    ];
    for (const [themeName, vars] of [
      ['dark', dark],
      ['light', light],
    ] as const) {
      for (const token of textTokens) {
        for (const surface of ['--bg-primary', '--bg-secondary', '--bg-elevated']) {
          expect(
            contrastRatio(vars[token], vars[surface]),
            `${themeName} ${token} on ${surface}`,
          ).toBeGreaterThanOrEqual(4.5);
        }
      }
    }
  });

  it('实心按钮底色与白色文字在明暗主题均达到 WCAG AA', () => {
    const { dark, light } = parseCssVariables();
    for (const [themeName, vars] of [
      ['dark', dark],
      ['light', light],
    ] as const) {
      for (const token of [
        '--color-primary-strong',
        '--color-danger-strong',
        '--color-warning-strong',
      ]) {
        expect(
          contrastRatio(vars[token], '#ffffff'),
          `${themeName} ${token} with white text`,
        ).toBeGreaterThanOrEqual(4.5);
      }
    }
  });
});
