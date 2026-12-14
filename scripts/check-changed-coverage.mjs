#!/usr/bin/env node
/**
 * 改动行覆盖率门槛：归一化 lcov 路径后交给 diff-cover。
 *
 * 用法：npm run coverage:changed
 * 基线：COVERAGE_BASE > origin/main > main > HEAD~1
 */
import { execFileSync, spawnSync } from 'node:child_process';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';

const LCOV = 'coverage/lcov.info';
const THRESHOLD = '70';

function resolveBase() {
  const candidates = [process.env.COVERAGE_BASE, 'origin/main', 'main', 'HEAD~1'].filter(Boolean);
  for (const ref of candidates) {
    try {
      execFileSync('git', ['rev-parse', '--verify', '--quiet', ref], { stdio: 'ignore' });
      return ref;
    } catch {
      // 尝试下一个候选基线
    }
  }
  return null;
}

if (!existsSync(LCOV)) {
  console.error(`[Coverage] 缺少 ${LCOV}，请先运行 npm run coverage`);
  process.exit(2);
}

const base = resolveBase();
if (!base) {
  console.error('[Coverage] 无法确定 diff 基线，请设置 COVERAGE_BASE');
  process.exit(2);
}

// Vitest root 为 frontend，lcov 路径是 src/...；git diff 是 frontend/src/...
const normalized = readFileSync(LCOV, 'utf8').replace(/^SF:src\//gm, 'SF:frontend/src/');
writeFileSync(LCOV, normalized);

console.log(`[Coverage] diff base: ${base}，改动行门槛: ${THRESHOLD}%`);
const result = spawnSync(
  'diff-cover',
  [LCOV, '--compare-branch', base, '--fail-under', THRESHOLD],
  { stdio: 'inherit', shell: process.platform === 'win32' },
);

if (result.error) {
  console.error("[Coverage] 无法运行 diff-cover，请执行 pip install -e '.[dev]'");
  process.exit(2);
}
process.exit(result.status ?? 1);
