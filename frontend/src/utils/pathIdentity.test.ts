import { describe, expect, it } from 'vitest';
import {
  baseNameForPath,
  isAbsoluteFsPath,
  pathKey,
  pathsEqual,
  platformIsWindows,
  resolveWorkspaceRelativePath,
} from './pathIdentity';

describe('platformIsWindows', () => {
  it('识别 Windows 平台标签且不把 Darwin 误判为 Windows', () => {
    expect(platformIsWindows('Win32')).toBe(true);
    expect(platformIsWindows('Windows')).toBe(true);
    expect(platformIsWindows('Windows NT 10.0')).toBe(true);
    expect(platformIsWindows('Darwin')).toBe(false);
    expect(platformIsWindows('Linux x86_64')).toBe(false);
  });
});

describe('Unix 路径语义（大小写敏感、反斜杠为普通字符）', () => {
  it('大小写不同或反斜杠不同的路径不相等', () => {
    expect(pathsEqual('/tmp/App.log', '/tmp/app.log', false)).toBe(false);
    expect(pathsEqual('/tmp/a\\b.log', '/tmp/a/b.log', false)).toBe(false);
    expect(pathsEqual('/tmp/app.log', '/tmp/app.log', false)).toBe(true);
    expect(pathsEqual('', '', false)).toBe(false);
  });

  it('绝对路径与 basename 保留字面反斜杠', () => {
    expect(isAbsoluteFsPath('/tmp/app.log', false)).toBe(true);
    expect(isAbsoluteFsPath('logs/app.log', false)).toBe(false);
    expect(isAbsoluteFsPath('C:/logs/app.log', false)).toBe(false);
    expect(baseNameForPath('/tmp/a\\b.log', false)).toBe('a\\b.log');
    expect(baseNameForPath('/tmp/logs/app.log', false)).toBe('app.log');
  });

  it('工作区相对路径还原不把字面反斜杠当分隔符', () => {
    expect(resolveWorkspaceRelativePath('/ws', 'logs/a\\b.log', false)).toBe('/ws/logs/a\\b.log');
    expect(resolveWorkspaceRelativePath('/ws', '/abs/app.log', false)).toBe('/abs/app.log');
  });
});

describe('Windows 路径语义（大小写不敏感、两种分隔符等价）', () => {
  it('盘符大小写与斜杠差异归一后相等', () => {
    expect(pathsEqual('C:\\Logs\\App.log', 'c:/logs/app.log', true)).toBe(true);
    expect(pathKey('C:\\Logs\\App.log', true)).toBe('c:/logs/app.log');
    expect(pathsEqual('C:\\Logs\\A.log', 'C:\\Logs\\B.log', true)).toBe(false);
  });

  it('绝对路径识别盘符/UNC，相对路径还原统一正斜杠', () => {
    expect(isAbsoluteFsPath('C:\\logs\\app.log', true)).toBe(true);
    expect(isAbsoluteFsPath('\\\\server\\share\\app.log', true)).toBe(true);
    expect(isAbsoluteFsPath('logs\\app.log', true)).toBe(false);
    expect(resolveWorkspaceRelativePath('C:\\ws', 'logs\\app.log', true)).toBe(
      'C:\\ws/logs/app.log',
    );
    expect(baseNameForPath('C:\\logs\\app.log', true)).toBe('app.log');
  });
});
