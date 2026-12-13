export const CI_MAX_WORKERS = 4;
export const LOCAL_MAX_WORKERS = 12;
export const MIN_WORKERS = 4;

/**
 * 前端测试 worker 数：
 * - CI 固定 4，避免 2 核 runner 超卖；
 * - 本地按可用 CPU 提升并发，上限 12、保底 4。
 */
export function resolveMaxWorkers(isCI: boolean, cpuCount: number): number {
  if (isCI) return CI_MAX_WORKERS;
  const available = Number.isFinite(cpuCount) ? Math.floor(cpuCount) : 0;
  return Math.min(LOCAL_MAX_WORKERS, Math.max(MIN_WORKERS, available));
}
