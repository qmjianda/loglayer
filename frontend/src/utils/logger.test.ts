import { readdirSync, readFileSync, statSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { isDebugEnabled, logger } from './logger';

const SRC_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');

function collectSourceFiles(dir: string, out: string[] = []): string[] {
  for (const entry of readdirSync(dir)) {
    const full = join(dir, entry);
    if (statSync(full).isDirectory()) {
      collectSourceFiles(full, out);
    } else if (/\.(ts|tsx)$/.test(entry) && !/\.test\.(ts|tsx)$/.test(entry)) {
      out.push(full);
    }
  }
  return out;
}

afterEach(() => {
  vi.unstubAllEnvs();
  vi.restoreAllMocks();
});

describe('统一 logger', () => {
  it('VITE_DEBUG 关闭时 debug 静默且 isDebugEnabled 为 false', () => {
    vi.stubEnv('VITE_DEBUG', '0');
    const debugSpy = vi.spyOn(console, 'debug').mockImplementation(() => {});
    const logSpy = vi.spyOn(console, 'log').mockImplementation(() => {});

    expect(isDebugEnabled()).toBe(false);
    logger.debug('Fetch', 'range=[0,10)', { rows: 10 });

    expect(debugSpy).not.toHaveBeenCalled();
    expect(logSpy).not.toHaveBeenCalled();
  });

  it('VITE_DEBUG=1 时 debug 输出带 [Module] 前缀并透传附加参数', () => {
    vi.stubEnv('VITE_DEBUG', '1');
    const debugSpy = vi.spyOn(console, 'debug').mockImplementation(() => {});

    expect(isDebugEnabled()).toBe(true);
    logger.debug('Fetch', 'range=[0,10)', { rows: 10 });

    expect(debugSpy).toHaveBeenCalledWith('[Fetch] range=[0,10)', { rows: 10 });
  });

  it('error/warn/info 始终输出且带模块前缀', () => {
    vi.stubEnv('VITE_DEBUG', '0');
    const errorSpy = vi.spyOn(console, 'error').mockImplementation(() => {});
    const warnSpy = vi.spyOn(console, 'warn').mockImplementation(() => {});
    const logSpy = vi.spyOn(console, 'log').mockImplementation(() => {});
    const error = new Error('boom');

    logger.error('Bridge', 'request failed', error);
    logger.warn('Icon', 'not found');
    logger.info('Timing', 'open_file wall=1');

    expect(errorSpy).toHaveBeenCalledWith('[Bridge] request failed', error);
    expect(warnSpy).toHaveBeenCalledWith('[Icon] not found');
    expect(logSpy).toHaveBeenCalledWith('[Timing] open_file wall=1');
  });

  it('业务源码不直接调用 console（统一日志模块与测试除外）', () => {
    const offenders: string[] = [];
    for (const file of collectSourceFiles(SRC_ROOT)) {
      const rel = relative(SRC_ROOT, file).replace(/\\/g, '/');
      if (rel === 'utils/logger.ts') continue;
      const source = readFileSync(file, 'utf-8');
      if (/\bconsole\s*\./.test(source)) offenders.push(rel);
    }
    expect(offenders).toEqual([]);
  });
});

describe('timingLog 兼容', () => {
  it('VITE_TIMING=1 经统一 logger 输出 [Timing] 前缀', async () => {
    vi.resetModules();
    vi.stubEnv('VITE_TIMING', '1');
    const logSpy = vi.spyOn(console, 'log').mockImplementation(() => {});
    const { timingLog } = await import('./timing');

    timingLog('open_file.entry', 'file-1');

    expect(logSpy).toHaveBeenCalledTimes(1);
    const output = String(logSpy.mock.calls[0][0]);
    expect(output.startsWith('[Timing] open_file.entry')).toBe(true);
    expect(output).toContain('file=file-1');
  });

  it('VITE_TIMING 关闭时无输出', async () => {
    vi.resetModules();
    vi.stubEnv('VITE_TIMING', '0');
    const logSpy = vi.spyOn(console, 'log').mockImplementation(() => {});
    const { timingLog } = await import('./timing');

    timingLog('open_file.entry', 'file-1');

    expect(logSpy).not.toHaveBeenCalled();
  });
});
