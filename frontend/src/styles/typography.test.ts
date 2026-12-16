import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const srcRoot = path.resolve(here, '..');
const indexCssPath = path.resolve(here, '../index.css');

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

describe('排版基础契约', () => {
  it('非测试源码不存在小于 11px 的硬编码字号', () => {
    const offenders: string[] = [];
    for (const file of collectSourceFiles(srcRoot)) {
      const text = fs.readFileSync(file, 'utf8');
      for (const match of text.matchAll(/text-\[(\d+(?:\.\d+)?)px\]/g)) {
        const size = Number(match[1]);
        if (size < 11) {
          offenders.push(`${path.relative(srcRoot, file)}: ${match[0]}`);
        }
      }
    }
    expect(offenders).toEqual([]);
  });

  it('不再使用 8px/9px/10px 的旧字号工具类', () => {
    const allSource = collectSourceFiles(srcRoot)
      .map((file) => fs.readFileSync(file, 'utf8'))
      .join('\n');
    expect(allSource).not.toMatch(/text-\[(8|9|10)px\]/);
  });

  it('全局基础字体栈包含中文回退字体', () => {
    const css = fs.readFileSync(indexCssPath, 'utf8');
    const bodyBlock = css.match(/body,\s*html\s*\{([\s\S]*?)\}/)?.[1] ?? '';
    const fontFamily = bodyBlock.match(/font-family\s*:\s*([^;]+);/)?.[1] ?? '';
    expect(fontFamily).toContain('PingFang SC');
    expect(fontFamily).toContain('Microsoft YaHei');
    expect(fontFamily).toContain('Noto Sans SC');
  });
});
