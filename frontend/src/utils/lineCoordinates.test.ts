import { beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('../bridge_client', () => ({
  physicalToVisualIndex: vi.fn(),
}));

import { physicalToVisualIndex } from '../bridge_client';
import { gotoLineTotalLines, resolveGotoLineVisualIndex } from './lineCoordinates';

const physicalToVisualMock = physicalToVisualIndex as ReturnType<typeof vi.fn>;

beforeEach(() => {
  vi.clearAllMocks();
});

describe('过滤视图行号坐标换算', () => {
  it('跳转到行按 1-based 物理行号转换为 0-based 可视索引', async () => {
    physicalToVisualMock.mockResolvedValue(3);
    const visual = await resolveGotoLineVisualIndex('f', 42);
    expect(physicalToVisualMock).toHaveBeenCalledWith('f', 41);
    expect(visual).toBe(3);
  });

  it('非法行号不请求后端', async () => {
    for (const line of [0, -1, 1.5, Number.NaN]) {
      expect(await resolveGotoLineVisualIndex('f', line)).toBe(-1);
    }
    expect(physicalToVisualMock).not.toHaveBeenCalled();
  });

  it('转换失败回退物理索引', async () => {
    physicalToVisualMock.mockResolvedValue(-1);
    expect(await resolveGotoLineVisualIndex('f', 5)).toBe(4);
  });

  it('跳转行总行数使用物理原始行数而非过滤后可见行数', () => {
    expect(gotoLineTotalLines({ lineCount: 3, rawCount: 1000 })).toBe(1000);
    expect(gotoLineTotalLines({ lineCount: 3, rawCount: 0 })).toBe(3);
    expect(gotoLineTotalLines(undefined)).toBe(0);
  });
});
