import { afterEach, describe, expect, it, vi } from 'vitest';
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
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

  it('已转换文件展示“已转换”与来源文件', () => {
    render(
      <InspectorFileHeader
        activeFile={{
          ...activeFile,
          name: 'converted-x.log',
          path: '/logs/.loglayer/converted/converted-x.log',
          isConverted: true,
          convertedFrom: {
            sourcePath: '/logs/original-bad.log',
            sourceName: 'original-bad.log',
            policyId: 'replace-invalid-nul-v1',
          },
        }}
      />,
    );
    expect(screen.getByText('已转换 · 来源 original-bad.log')).toBeTruthy();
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

  it('连续复制时旧定时器不提前清除新的成功状态', async () => {
    vi.useFakeTimers();
    try {
      copyTextWithFeedback.mockResolvedValue(true);
      render(<InspectorFileHeader activeFile={activeFile} />);

      await act(async () => {
        fireEvent.click(screen.getByTitle('复制完整路径'));
        await Promise.resolve();
      });
      expect(screen.getByTitle('已复制完整路径')).toBeTruthy();

      await act(async () => {
        vi.advanceTimersByTime(800);
      });
      await act(async () => {
        fireEvent.click(screen.getByTitle('已复制完整路径'));
        await Promise.resolve();
      });

      await act(async () => {
        vi.advanceTimersByTime(800);
      });
      expect(screen.getByTitle('已复制完整路径')).toBeTruthy();

      await act(async () => {
        vi.advanceTimersByTime(700);
      });
      expect(screen.getByTitle('复制完整路径')).toBeTruthy();
    } finally {
      vi.useRealTimers();
    }
  });
});
