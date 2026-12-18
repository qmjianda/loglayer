import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const srcRoot = path.resolve(here, '..');

const LEGACY_FILES = [
  'components/InspectorPresets.tsx',
  'components/common/ContextMenu.tsx',
  'contexts/FileContext.tsx',
  'contexts/LayerContext.tsx',
  'contexts/index.ts',
  'utils/sqlParser.ts',
];

const LEGACY_NAMES = [
  'InspectorPresets',
  'ContextMenu',
  'FileContext',
  'LayerContext',
  'sqlParser',
];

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

describe('废弃组件清理契约', () => {
  it('不存在未被生产代码引用的 legacy 组件/状态/工具文件', () => {
    const existing = LEGACY_FILES.filter((relative) => fs.existsSync(path.join(srcRoot, relative)));
    expect(existing).toEqual([]);
  });

  it('生产源码不引用被弃用组件/状态/工具的导入路径', () => {
    const files = collectSourceFiles(srcRoot);
    const forbidden = new RegExp(`from\\s+['"][^'"]*(?:${LEGACY_NAMES.join('|')})(?:/index)?['"]`);
    const offenders = files
      .filter((file) => {
        if (path.resolve(file) === path.resolve(here, 'legacyComponentGuard.test.ts')) return false;
        return forbidden.test(fs.readFileSync(file, 'utf8'));
      })
      .map((file) => path.relative(srcRoot, file));
    expect(offenders).toEqual([]);
  });
});
