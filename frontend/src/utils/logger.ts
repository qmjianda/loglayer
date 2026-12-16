/**
 * 前端统一日志工具。
 *
 * - 调试日志默认关闭，仅在构建期 VITE_DEBUG=1 时输出；关闭时 logger.debug 直接返回。
 * - 热路径请先用 isDebugEnabled() 预判再构造日志字符串，避免关闭时的格式化开销。
 * - 所有输出统一 `[Module] message` 前缀。
 */
type ConsoleMethod = 'debug' | 'log' | 'warn' | 'error';

export function isDebugEnabled(): boolean {
  return import.meta.env.VITE_DEBUG === '1';
}

function emit(method: ConsoleMethod, module: string, message: string, args: unknown[]): void {
  // eslint-disable-next-line no-console
  console[method](`[${module}] ${message}`, ...args);
}

export const logger = {
  debug(module: string, message: string, ...args: unknown[]): void {
    if (!isDebugEnabled()) return;
    emit('debug', module, message, args);
  },
  info(module: string, message: string, ...args: unknown[]): void {
    emit('log', module, message, args);
  },
  warn(module: string, message: string, ...args: unknown[]): void {
    emit('warn', module, message, args);
  },
  error(module: string, message: string, ...args: unknown[]): void {
    emit('error', module, message, args);
  },
};
