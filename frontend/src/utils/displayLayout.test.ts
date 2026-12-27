import { describe, expect, it } from 'vitest';
import { applyDisplayLayoutFields, applyDisplayLayoutToFiles } from './displayLayout';

const layout = {
  displayLen: 5,
  hiddenRunCount: 2,
  expandedRunCount: 1,
  layoutRevision: 3,
};

interface TestFile {
  id: string;
  displayCount?: number;
  hiddenRunCount?: number;
  expandedRunCount?: number;
  layoutRevision?: number;
}

describe('显示布局合并工具', () => {
  it('无布局时保持文件对象不变', () => {
    const file = { id: 'f1', displayCount: 2 };
    expect(applyDisplayLayoutFields(file, null)).toBe(file);
    expect(applyDisplayLayoutFields(file, undefined)).toBe(file);
  });

  it('有布局时写入显示行数、隐藏段、展开段与修订号', () => {
    const file = { id: 'f1', displayCount: 2, extra: 'keep' };
    expect(applyDisplayLayoutFields(file, layout)).toEqual({
      id: 'f1',
      displayCount: 5,
      hiddenRunCount: 2,
      expandedRunCount: 1,
      layoutRevision: 3,
      extra: 'keep',
    });
  });

  it('按修订号单调更新目标文件且保持无变化时数组引用', () => {
    const files: TestFile[] = [
      { id: 'f1', displayCount: 2, hiddenRunCount: 1, expandedRunCount: 0, layoutRevision: 3 },
      { id: 'f2', displayCount: 2, hiddenRunCount: 1, expandedRunCount: 0, layoutRevision: 3 },
    ];

    // 文件不存在
    expect(applyDisplayLayoutToFiles(files, 'missing', layout)).toBe(files);
    // 修订号倒退
    expect(
      applyDisplayLayoutToFiles(files, 'f1', { ...layout, layoutRevision: 2, displayLen: 9 }),
    ).toBe(files);
    // 字段完全一致
    expect(
      applyDisplayLayoutToFiles(files, 'f1', {
        displayLen: 2,
        hiddenRunCount: 1,
        expandedRunCount: 0,
        layoutRevision: 3,
      }),
    ).toBe(files);

    const next = applyDisplayLayoutToFiles(files, 'f2', layout);
    expect(next).not.toBe(files);
    expect(next[0]).toBe(files[0]);
    expect(next[1]).toMatchObject({
      id: 'f2',
      displayCount: 5,
      hiddenRunCount: 2,
      expandedRunCount: 1,
      layoutRevision: 3,
    });
  });

  it('缺少修订号的文件按 0 处理并可接受新布局', () => {
    const files: TestFile[] = [{ id: 'f1' }];
    const next = applyDisplayLayoutToFiles(files, 'f1', layout);
    expect(next[0]).toMatchObject({
      displayCount: 5,
      hiddenRunCount: 2,
      expandedRunCount: 1,
      layoutRevision: 3,
    });
  });
});
