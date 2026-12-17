import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { InspectorFileHeader } from './InspectorFileHeader';
import type { FileData } from '../hooks/useFileManagement';

const copyTextWithFeedback = vi.fn();
vi.mock('../utils/clipboard', () => ({
  copyTextWithFeedback: (...args: unknown[]) => copyTextWithFeedback(...args),
}));

afterEach(() => {
  cleanup();
  copyTextWithFeedback.mockReset();
});

const activeFile: FileData = {
  id: 'f1',
  name: 'app.log',
  path: '/logs/app.log',
  size: 1024,
  lineCount: 100,
  rawCount: 100,
  layers: [],
  isBridged: true,
};

describe('InspectorFileHeader', () => {
  it('展示文件名与完整路径，不显示级别统计', () => {
    render(<InspectorFileHeader activeFile={activeFile} />);
    expect(screen.getByText('app.log')).toBeTruthy();
    expect(screen.getByText('/logs/app.log')).toBeTruthy();
    expect(screen.queryByTestId('summary-stats')).toBeNull();
    expect(screen.queryByTestId('summary-skeleton')).toBeNull();
    expect(screen.queryByText(/FATAL/)).toBeNull();
    expect(screen.queryByText(/ERROR/)).toBeNull();
  });

  it('点击复制按钮复制完整路径并给出成功状态', async () => {
    copyTextWithFeedback.mockResolvedValue(true);
    render(<InspectorFileHeader activeFile={activeFile} />);
    fireEvent.click(screen.getByTitle('复制完整路径'));
    await waitFor(() => {
      expect(copyTextWithFeedback).toHaveBeenCalledWith(
        '/logs/app.log',
        '已复制完整路径',
        '/logs/app.log',
      );
    });
    await waitFor(() => expect(screen.getByTitle('已复制完整路径')).toBeTruthy());
  });
});
