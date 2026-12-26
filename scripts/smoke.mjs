#!/usr/bin/env node
// 跨平台二进制冒烟：在临时目录启动单二进制，验证版本、内嵌首页与静态资源。
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const bin = resolve(process.argv[2] ?? 'target/release/loglayer');
const port = 12345 + Math.floor(Math.random() * 2000);
const workdir = mkdtempSync(join(tmpdir(), 'loglayer-smoke-'));
const child = spawn(bin, ['--no-browser', '--port', String(port)], {
  cwd: workdir,
  stdio: ['ignore', 'pipe', 'pipe'],
});
let logs = '';
child.stdout.on('data', (d) => (logs += d.toString()));
child.stderr.on('data', (d) => (logs += d.toString()));

async function waitFor(url, timeoutMs = 15000) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    try {
      const res = await fetch(url);
      if (res.ok) return res;
    } catch {
      // retry
    }
    await new Promise((r) => setTimeout(r, 150));
  }
  throw new Error(`timeout waiting for ${url}\n${logs}`);
}

let failed = false;
try {
  const versionRes = await waitFor(`http://127.0.0.1:${port}/api/version`);
  const version = await versionRes.json();
  if (!version.version) throw new Error('missing version in /api/version');
  const indexRes = await fetch(`http://127.0.0.1:${port}/`);
  const html = await indexRes.text();
  if (indexRes.status !== 200 || !html.includes('LogLayer')) {
    throw new Error(`embedded index invalid: status=${indexRes.status}`);
  }
  const asset = html.match(/assets\/[^"']+\.(?:js|css)/)?.[0];
  if (!asset) throw new Error('embedded index missing asset reference');
  const assetRes = await fetch(`http://127.0.0.1:${port}/${asset}`);
  if (assetRes.status !== 200 || !(await assetRes.text()).length) {
    throw new Error(`embedded asset ${asset} failed: status=${assetRes.status}`);
  }
  const missing = await fetch(`http://127.0.0.1:${port}/api/does-not-exist`);
  if (missing.status !== 404) throw new Error(`unknown api should 404, got ${missing.status}`);
  console.log(`[smoke] OK ${bin} v${version.version} (${workdir})`);
} catch (error) {
  failed = true;
  console.error(`[smoke] FAILED: ${error instanceof Error ? error.message : error}`);
} finally {
  child.kill('SIGTERM');
  await new Promise((r) => setTimeout(r, 200));
  if (!child.killed) child.kill('SIGKILL');
  rmSync(workdir, { recursive: true, force: true });
}
process.exit(failed ? 1 : 0);
