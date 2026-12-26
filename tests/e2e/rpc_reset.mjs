#!/usr/bin/env node
// E2E 用例间清理：通过 /rpc 关闭所有会话并清空指定工作区布局/文件历史。
const args = process.argv.slice(2);
let port = 12345;
const dirs = [];
for (let i = 0; i < args.length; i += 1) {
  if (args[i] === '--port') port = Number(args[++i] || port);
  else if (args[i] === '--dir') dirs.push(args[++i]);
}

const ws = new WebSocket(`ws://127.0.0.1:${port}/rpc`);
let seq = 0;
const pending = new Map();
const timeout = setTimeout(() => {
  console.error('[rpc_reset] timeout');
  process.exit(1);
}, 8000);

function call(frame) {
  return new Promise((resolve, reject) => {
    pending.set(frame.requestId, { resolve, reject });
    ws.send(JSON.stringify(frame));
  });
}

function request(command) {
  const requestId = `reset-${++seq}`;
  return call({ type: 'request', requestId, expectedRevision: null, command });
}

ws.onmessage = (event) => {
  let msg;
  try {
    msg = JSON.parse(String(event.data));
  } catch {
    return;
  }
  if (msg.type !== 'response') return;
  const entry = pending.get(msg.requestId);
  if (!entry) return;
  pending.delete(msg.requestId);
  if (msg.status === 'ok') entry.resolve(msg.result);
  else entry.reject(new Error(`${msg.error?.code}: ${msg.error?.message}`));
};

ws.onerror = () => {
  clearTimeout(timeout);
  console.error('[rpc_reset] websocket error');
  process.exit(1);
};

ws.onopen = async () => {
  try {
    await call({ type: 'subscribe', requestId: 'reset-sub', sinceSequence: null, fileIds: null });
    const diag = await request({ kind: 'get_diagnostics' });
    const report = diag.kind === 'diagnostics' ? diag.report : { sessions: [] };
    for (const session of report.sessions || []) {
      try {
        await request({ kind: 'close_file', fileId: session.fileId });
      } catch {
        // 会话可能已被 UI 关闭
      }
    }
    for (const dir of dirs) {
      try {
        await request({
          kind: 'put_workspace_state',
          folderPath: dir,
          key: 'layout',
          value: '',
        });
        await request({
          kind: 'put_workspace_files',
          folderPath: dir,
          files: [],
        });
      } catch {
        // 目录可能已清理
      }
    }
    ws.close();
    clearTimeout(timeout);
    process.exit(0);
  } catch (error) {
    ws.close();
    clearTimeout(timeout);
    console.error(`[rpc_reset] ${error instanceof Error ? error.message : error}`);
    process.exit(1);
  }
};
