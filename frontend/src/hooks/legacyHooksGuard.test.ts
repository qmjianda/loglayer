import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const srcRoot = path.resolve(here, '..');
const hooksRoot = path.join(srcRoot, 'hooks');

const LEGACY_HOOK_FILES = [
  'logViewer.ts',
  'useCanvasRender.ts',
  'useContextMenu.ts',
  'useDrag.ts',
  'useFileState.ts',
  'useLoadingState.ts',
  'useSelection.ts',
];

const LEGACY_EXPORT_NAMES = [
  'useCanvasRender',
  'useContextMenu',
  'useDrag',
  'useFileState',
  'useLoadingState',
  'useSelection',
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

describe('废弃 hooks 清理契约', () => {
  it('不存在未使用的 legacy hooks 与废弃的 logViewer 聚簇导出', () => {
    const existing = LEGACY_HOOK_FILES.filter((name) => fs.existsSync(path.join(hooksRoot, name)));
    expect(existing).toEqual([]);
  });

  it('hooks barrel 不再导出废弃 hooks，生产代码无引用', () => {
    const barrel = fs.readFileSync(path.join(hooksRoot, 'index.ts'), 'utf8');
    for (const name of LEGACY_EXPORT_NAMES) {
      expect(barrel).not.toMatch(new RegExp(`export\\s+\\*\\s+from\\s+'\\./${name}'`));
    }

    const files = collectSourceFiles(srcRoot).filter(
      (file) => file !== path.join(hooksRoot, 'index.ts'),
    );
    const forbidden = new RegExp(`\\b(${LEGACY_EXPORT_NAMES.join('|')})\\b`);
    const offenders = files
      .filter((file) => forbidden.test(fs.readFileSync(file, 'utf8')))
      .map((file) => path.relative(srcRoot, file));
    expect(offenders).toEqual([]);
  });
});
