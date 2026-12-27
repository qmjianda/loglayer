/**
 * 过滤视图行号坐标换算共享防线。
 *
 * 对外行号一律为 1-based 物理行号（与主行号列、书签、搜索结果一致）；
 * 查看器内部滚动/高亮使用 0-based 可视行索引（过滤后的可见行序号）。
 * 所有跳转入口必须经此处把物理行号换算为可视索引，避免在过滤视图下错位。
 */
import { physicalToVisualIndex } from '../bridge_client';

interface FileLineCounts {
  lineCount: number;
  rawCount: number;
}

/** 跳转到行控件允许的行号上限：物理原始行数优先，缺失时回退可见行数。 */
export function gotoLineTotalLines(file: FileLineCounts | undefined): number {
  if (!file) return 0;
  return file.rawCount > 0 ? file.rawCount : file.lineCount;
}

/**
 * 将用户输入的 1-based 物理行号解析为查看器 0-based 可视行索引。
 * 非法行号返回 -1；后端换算失败（-1）时回退为物理索引（无过滤语义）。
 */
export async function resolveGotoLineVisualIndex(
  fileId: string,
  lineNumber: number,
): Promise<number> {
  if (!Number.isInteger(lineNumber) || lineNumber < 1) return -1;
  const physicalIndex = lineNumber - 1;
  const visual = await physicalToVisualIndex(fileId, physicalIndex);
  return visual >= 0 ? visual : physicalIndex;
}
