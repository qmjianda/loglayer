/**
 * 悬停显隐操作控件键盘可见性契约。
 *
 * 仅通过 `opacity-0 group-hover:opacity-100` 显示的列表/树操作按钮，键盘 Tab
 * 聚焦时仍为透明（可聚焦但不可见），必须同时提供 `focus-visible:opacity-100`。
 */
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
    } else if (/\.(tsx?|jsx?)$/.test(entry.name) && !/\.(test|spec)\./.test(entry.name)) {
      files.push(full);
    }
  }
  return files;
}

const CLASS_ATTR = /className=(?:"([^"]*)"|'([^']*)'|\{\s*(?:`([^`]*)`|"([^"]*)"|'([^']*)')\s*\})/g;
const HIDDEN_ONLY = /(?:^|\s)opacity-0(?:\s|$)/;
const HOVER_REVEAL = /group-hover(?:\/[^:\s]+)?:opacity-100/;
const FOCUS_REVEAL = /focus-visible:opacity-100/;

describe('悬停显隐操作控件键盘可见性契约', () => {
  it('opacity-0 + group-hover:opacity-100 的控件必须同时在 focus-visible 时显现', () => {
    const offenders: string[] = [];
    for (const file of collectSourceFiles(srcRoot)) {
      const source = fs.readFileSync(file, 'utf8');
      for (const match of source.matchAll(CLASS_ATTR)) {
        const value = match[1] ?? match[2] ?? match[3] ?? match[4] ?? match[5] ?? '';
        if (!HIDDEN_ONLY.test(value) || !HOVER_REVEAL.test(value) || FOCUS_REVEAL.test(value)) {
          continue;
        }
        const line = source.slice(0, match.index).split('\n').length;
        const relative = path.relative(srcRoot, file).split(path.sep).join('/');
        offenders.push(`${relative}:${line}`);
      }
    }
    expect(offenders).toEqual([]);
  });
});
