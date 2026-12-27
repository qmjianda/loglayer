/**
 * 路径身份比较与相对路径还原的共享防线。
 *
 * Windows 路径大小写不敏感、反斜杠是分隔符；Unix 路径大小写敏感、反斜杠是合法
 * 文件名字符。所有路径比较/存储还原必须按运行平台选择语义，避免把 Unix 上的
 * `/tmp/App.log` 与 `/tmp/app.log`、`/tmp/a\b.log` 与 `/tmp/a/b.log` 误判为同一文件。
 */

/** 平台标签判定：`\b` 防止 "Darwin" 被误判为 Windows。 */
export function platformIsWindows(label: string): boolean {
  return /\bwin/i.test(label);
}

export function isWindowsPlatform(): boolean {
  if (typeof navigator === 'undefined') return false;
  const nav = navigator as Navigator & { userAgentData?: { platform?: string } };
  const platform = nav.userAgentData?.platform || nav.platform || nav.userAgent || '';
  return platformIsWindows(platform);
}

/** 平台感知的路径比较键：仅 Windows 统一分隔符并忽略大小写，Unix 原样保留。 */
export function pathKey(path: string | null | undefined, windows = isWindowsPlatform()): string {
  if (!path) return '';
  return windows ? path.replace(/\\/g, '/').toLowerCase() : path;
}

export function pathsEqual(
  left: string | null | undefined,
  right: string | null | undefined,
  windows = isWindowsPlatform(),
): boolean {
  const leftKey = pathKey(left, windows);
  return leftKey !== '' && leftKey === pathKey(right, windows);
}

/** 判断路径是否为绝对路径（Windows 盘符/UNC/前导斜杠；Unix 仅前导 `/`）。 */
export function isAbsoluteFsPath(
  path: string | null | undefined,
  windows = isWindowsPlatform(),
): boolean {
  if (!path) return false;
  if (!windows) return path.startsWith('/');
  const normalized = path.replace(/\\/g, '/');
  return normalized.startsWith('/') || /^[a-z]:\//i.test(normalized);
}

/** 平台感知的 basename：Unix 不把反斜杠当分隔符。 */
export function baseNameForPath(path: string, windows = isWindowsPlatform()): string {
  if (!path) return '';
  const trimmed = windows ? path.replace(/[/\\]+$/, '') : path.replace(/\/+$/, '');
  if (!trimmed) return path;
  if (windows) {
    const parts = trimmed.split(/[/\\]/);
    return parts[parts.length - 1] || path;
  }
  const slash = trimmed.lastIndexOf('/');
  return slash >= 0 ? trimmed.slice(slash + 1) || path : trimmed;
}

/** 将工作区配置中的相对路径还原为绝对路径；Unix 保留路径中的字面反斜杠。 */
export function resolveWorkspaceRelativePath(
  workspaceRoot: string,
  path: string,
  windows = isWindowsPlatform(),
): string {
  if (!path) return path;
  if (isAbsoluteFsPath(path, windows)) return path;
  const relative = windows ? path.replace(/\\/g, '/') : path;
  return `${workspaceRoot}/${relative}`;
}
