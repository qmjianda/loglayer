#!/usr/bin/env node
// 跨平台二进制冒烟：在临时目录启动单二进制，验证版本、内嵌首页、RPC 打开/时间过滤/搜索/书签/导出。
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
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

class RpcSession {
  constructor(url) {
    this.ws = new WebSocket(url);
    this.nextId = 0;
    this.pending = new Map();
    this.ws.onmessage = (event) => {
      const msg = JSON.parse(String(event.data));
      if (msg.type !== 'response') return;
      const pending = this.pending.get(msg.requestId);
      if (!pending) return;
      this.pending.delete(msg.requestId);
      if (msg.status === 'ok') pending.resolve(msg.result);
      else pending.reject(new Error(`${msg.error?.code}: ${msg.error?.message}`));
    };
  }

  async open() {
    await new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error('rpc open timeout')), 10000);
      this.ws.onopen = () => {
        clearTimeout(timer);
        resolve();
      };
      this.ws.onerror = () => {
        clearTimeout(timer);
        reject(new Error('rpc open failed'));
      };
    });
  }

  subscribe() {
    const requestId = `sub-${++this.nextId}`;
    return this.sendRaw({ type: 'subscribe', requestId, sinceSequence: null, fileIds: null });
  }

  call(command) {
    const requestId = `req-${++this.nextId}`;
    return this.sendRaw({ type: 'request', requestId, expectedRevision: null, command });
  }

  sendRaw(frame) {
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.pending.delete(frame.requestId);
        reject(new Error(`rpc timeout ${frame.requestId}`));
      }, 15000);
      this.pending.set(frame.requestId, {
        resolve: (value) => {
          clearTimeout(timer);
          resolve(value);
        },
        reject: (error) => {
          clearTimeout(timer);
          reject(error);
        },
      });
      this.ws.send(JSON.stringify(frame));
    });
  }

  close() {
    try {
      this.ws.close();
    } catch {
      // ignore
    }
  }
}

async function exerciseRpc(port) {
  const logPath = join(workdir, 'smoke.log');
  writeFileSync(
    logPath,
    [
      '2024-01-15 10:00:00 INFO boot',
      '2024-01-15 10:01:00 ERROR needle failure',
      '2024-01-15 10:02:00 INFO done',
      '',
    ].join('\n'),
    'utf8',
  );
  const rpc = new RpcSession(`ws://127.0.0.1:${port}/rpc`);
  await rpc.open();
  const snapshot = await rpc.subscribe();
  if (snapshot.kind !== 'snapshot') throw new Error('subscribe did not return snapshot');

  const opened = await rpc.call({
    kind: 'open_file',
    fileId: 'smoke-f',
    path: logPath,
    encoding: null,
  });
  if (opened.kind !== 'file_info' || opened.file.lineCount !== 3) {
    throw new Error(`open_file unexpected: ${JSON.stringify(opened)}`);
  }

  const view = await rpc.call({
    kind: 'apply_view',
    fileId: 'smoke-f',
    layers: [
      {
        id: 'time',
        type: 'TIME_RANGE_FILTER',
        name: 'time',
        enabled: true,
        config: {
          start_time: '2024-01-15 10:00:30',
          end_time: '2024-01-15 10:01:30',
          time_format: 'auto',
          exclude_outside_range: true,
        },
      },
    ],
    search: {
      query: 'needle',
      regex: false,
      caseSensitive: false,
      wholeWord: false,
      mode: 'highlight',
    },
  });
  if (view.kind !== 'ack' || !view.ok) throw new Error('apply_view failed');

  const lines = await rpc.call({
    kind: 'read_visible_lines',
    fileId: 'smoke-f',
    startLine: 0,
    count: 10,
    sessionId: null,
    revision: null,
  });
  if (lines.kind !== 'visible_lines') throw new Error('read_visible_lines failed');
  const rows = lines.lines.rows.filter(Boolean);
  if (rows.length !== 1 || rows[0].index !== 1 || !rows[0].content.includes('ERROR needle')) {
    throw new Error(`time filter/search result unexpected: ${JSON.stringify(rows)}`);
  }

  const bookmarked = await rpc.call({
    kind: 'toggle_bookmark',
    fileId: 'smoke-f',
    lineIndex: 1,
  });
  if (
    bookmarked.kind !== 'bookmarks' ||
    bookmarked.bookmarks.length !== 1 ||
    !bookmarked.bookmarks[0].anchor
  ) {
    throw new Error(`bookmark unexpected: ${JSON.stringify(bookmarked)}`);
  }

  const exported = await rpc.call({
    kind: 'export_visible_content',
    fileId: 'smoke-f',
    format: 'txt',
    includeLineNumbers: true,
  });
  if (
    exported.kind !== 'export_content' ||
    !exported.export.content.includes('ERROR needle')
  ) {
    throw new Error(`export unexpected: ${JSON.stringify(exported)}`);
  }

  await rpc.call({ kind: 'close_file', fileId: 'smoke-f' });
  rpc.close();
}

let failed = false;
try {
  const versionRes = await waitFor(`http://127.0.0.1:${port}/health`);
  const version = await versionRes.json();
  if (!version.version || version.status !== 'ok') {
    throw new Error('missing version in /health');
  }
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
  const missing = await fetch(`http://127.0.0.1:${port}/missing-asset.js`);
  if (missing.status !== 404) throw new Error(`missing asset should 404, got ${missing.status}`);
  const legacyApi = await fetch(`http://127.0.0.1:${port}/api/version`);
  if (legacyApi.status !== 404) {
    throw new Error(`legacy REST route should be removed (404), got ${legacyApi.status}`);
  }
  await exerciseRpc(port);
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
