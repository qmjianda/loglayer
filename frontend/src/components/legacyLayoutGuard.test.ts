import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const srcRoot = path.resolve(here, '..');

function collectSourceFiles(dir: string): string[] {
  const files: string[] = [];
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      files.push(...collectSourceFiles(full));
    } else if (/\.(tsx?|jsx?|css)$/.test(entry.name) && !/\.(test|spec)\./.test(entry.name)) {
      files.push(full);
    }
  }
  return files;
}

describe('布局组件清理契约', () => {
  it('不存在未使用的 legacy MainLayout 组件与硬编码 Show Sidebar 文案', () => {
    const files = collectSourceFiles(srcRoot);
    const offenders = files.filter((file) => {
      if (path.basename(file) === 'MainLayout.tsx') return true;
      const text = fs.readFileSync(file, 'utf8');
      return text.includes('Show Sidebar');
    });
    expect(offenders.map((f) => path.relative(srcRoot, f))).toEqual([]);
  });
});
