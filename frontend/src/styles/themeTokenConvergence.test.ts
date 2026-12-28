import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const srcRoot = path.resolve(here, '..');
const indexCssPath = path.resolve(here, '../index.css');

const css = fs.readFileSync(indexCssPath, 'utf8');
const remotePickerCss = fs.readFileSync(
  path.resolve(here, '../components/RemotePathPicker.css'),
  'utf8',
);

const ARBITRARY_HEX_COLOR_CLASS_RE =
  /(?<![\w-])(?:[a-z-]+:)*(?:bg|text|border|ring|fill|stroke|divide|outline|shadow|accent|decoration|placeholder|caret|from|to|via)-\[#[0-9a-fA-F]{3,8}\]/g;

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

  it('非测试源码不使用任意内联 hex 颜色类', () => {
    const offenders: string[] = [];
    for (const file of collectSourceFiles(srcRoot)) {
      const text = fs.readFileSync(file, 'utf8');
      for (const match of text.matchAll(ARBITRARY_HEX_COLOR_CLASS_RE)) {
        offenders.push(`${path.relative(srcRoot, file)}: ${match[0]}`);
      }
    }
    expect(offenders).toEqual([]);
  });

  it('弱化文字在输入/悬停/活动表面上同样达到 WCAG AA', () => {
    const { dark, light } = parseCssVariables();
    for (const [themeName, vars] of [
      ['dark', dark],
      ['light', light],
    ] as const) {
      for (const surface of [
        '--bg-primary',
        '--bg-secondary',
        '--bg-elevated',
        '--input-bg',
        '--hover-bg',
        '--active-bg',
      ]) {
        expect(
          contrastRatio(vars['--fg-muted'], vars[surface]),
          `${themeName} --fg-muted on ${surface}`,
        ).toBeGreaterThanOrEqual(4.5);
      }
    }
  });

  it('RemotePathPicker 自定义 CSS 复用语义 Token 且各状态达到 WCAG AA', () => {
    const { dark, light } = parseCssVariables();
    const rppVars: Record<string, string> = {};
    for (const match of remotePickerCss.matchAll(/--([\w-]+)\s*:\s*([^;]+);/g)) {
      rppVars[`--${match[1]}`] = match[2].trim();
    }
    const resolveColor = (value: string, themeVars: Record<string, string>): string => {
      let current = value.trim();
      for (let depth = 0; depth < 8; depth += 1) {
        const alias = current.match(/^var\((--[\w-]+)\)$/);
        if (!alias) break;
        current = (themeVars[alias[1]] ?? rppVars[alias[1]] ?? '').trim();
      }
      return current;
    };
    // 防止组件自建调色板绕过语义 Token：文本/背景声明不得直接写死 hex。
    const rawHexDeclarations = [
      ...remotePickerCss.matchAll(
        /^\s*(?:color|background(?:-color)?)\s*:\s*#[0-9a-fA-F]{3,8}\s*;/gm,
      ),
    ];
    expect(
      rawHexDeclarations.map((match) => match[0].trim()),
      'RemotePathPicker.css 不允许硬编码 hex 文本/背景色',
    ).toEqual([]);

    const requiredVars = [
      '--rpp-bg-primary',
      '--rpp-bg-secondary',
      '--rpp-bg-tertiary',
      '--rpp-bg-input',
      '--rpp-text-primary',
      '--rpp-text-secondary',
      '--rpp-accent',
      '--rpp-accent-hover',
      '--rpp-accent-bg',
      '--rpp-on-accent',
      '--rpp-selected-bg',
      '--rpp-error',
    ];
    for (const name of requiredVars) {
      expect(rppVars[name], `RemotePathPicker.css 缺少 ${name}`).toBeDefined();
    }

    for (const [themeName, vars] of [
      ['dark', dark],
      ['light', light],
    ] as const) {
      const color = (name: string) => resolveColor(rppVars[name], vars);
      const pairs: Array<[string, string, string]> = [
        ['--rpp-text-primary', '--rpp-bg-primary', '主要文本/主背景'],
        ['--rpp-text-primary', '--rpp-bg-secondary', '主要文本/次背景'],
        ['--rpp-text-secondary', '--rpp-bg-primary', '次要文本/主背景'],
        ['--rpp-text-secondary', '--rpp-bg-secondary', '次要文本/次背景'],
        ['--rpp-text-secondary', '--rpp-bg-tertiary', '次要文本/悬停背景'],
        ['--rpp-text-secondary', '--rpp-bg-input', '占位/输入框背景'],
        ['--rpp-accent', '--rpp-bg-primary', '面包屑链接/主背景'],
        ['--rpp-accent-hover', '--rpp-bg-primary', '面包屑悬停/主背景'],
        ['--rpp-error', '--rpp-bg-primary', '错误提示/主背景'],
        ['--rpp-on-accent', '--rpp-accent-bg', '主按钮文字/主按钮背景'],
        ['--rpp-on-accent', '--rpp-selected-bg', '选中行文字/选中背景'],
      ];
      for (const [fgName, bgName, label] of pairs) {
        const fg = color(fgName);
        const bg = color(bgName);
        expect(fg, `${themeName} ${fgName} 未解析为颜色`).toMatch(/^#[0-9a-fA-F]{3,8}$/);
        expect(bg, `${themeName} ${bgName} 未解析为颜色`).toMatch(/^#[0-9a-fA-F]{3,8}$/);
        expect(
          contrastRatio(fg, bg),
          `${themeName} ${label} (${fg} on ${bg})`,
        ).toBeGreaterThanOrEqual(4.5);
      }
    }

    expect(remotePickerCss).toMatch(
      /\.rpp-item\[data-selected="true"\]\s*\{[^}]*background:\s*var\(--rpp-selected-bg\)/s,
    );
    expect(remotePickerCss).toMatch(
      /\.rpp-item\[data-selected="true"\]\s+\.rpp-item-(?:name|path|size|icon)[^{]*\{[^}]*color:\s*var\(--rpp-on-accent\)/s,
    );
    expect(remotePickerCss).toMatch(
      /\.rpp-btn-primary\s*\{[^}]*background:\s*var\(--rpp-accent-bg\)/s,
    );
  });
});
