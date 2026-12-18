import { describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/react';
import { PerformanceIndicator } from './PerformanceIndicator';

const metrics = {
  fps: 60,
  memoryMB: 42,
  cacheUsed: 10,
  cacheTotal: 100,
  isLowFps: false,
  isHighMemory: false,
};

describe('PerformanceIndicator 主题对比度', () => {
  it('使用语义主题 token 而非硬编码白色，浅色主题下仍可读', () => {
    const { container } = render(<PerformanceIndicator metrics={metrics} visible />);
    const root = container.firstElementChild as HTMLElement;
    expect(root.className).toContain('bg-theme-elevated');
    expect(root.className).toContain('border-theme-subtle');
    expect(root.className).not.toMatch(/(?:bg|text|border)-white\//);
    expect(screen.getByText('60 FPS')).toBeTruthy();
    expect(screen.getByText('42 MB')).toBeTruthy();
    expect(screen.getByText('10/100')).toBeTruthy();
  });

  it('低帧率与高内存使用语义危险色', () => {
    render(
      <PerformanceIndicator
        metrics={{ ...metrics, fps: 12, memoryMB: 900, isLowFps: true, isHighMemory: true }}
        visible
      />,
    );
    expect(screen.getByText('12 FPS').className).toContain('text-theme-danger');
    expect(screen.getByText('900 MB').className).toContain('text-theme-danger');
  });
});
