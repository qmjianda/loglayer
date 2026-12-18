import React from 'react';
import { PerformanceMetrics } from '../hooks/useVirtualScroll';

interface PerformanceIndicatorProps {
  metrics: PerformanceMetrics;
  visible: boolean;
}

export const PerformanceIndicator: React.FC<PerformanceIndicatorProps> = ({ metrics, visible }) => {
  if (!visible) return null;

  return (
    <div className="flex items-center space-x-2 px-2 py-0.5 rounded bg-theme-elevated/90 border border-theme-subtle font-mono text-[11px] text-theme-primary shadow-sm">
      <span className={metrics.isLowFps ? 'text-theme-danger' : 'text-theme-success'}>
        {metrics.fps} FPS
      </span>
      <span className="text-theme-muted">|</span>
      <span className={metrics.isHighMemory ? 'text-theme-danger' : 'text-theme-secondary'}>
        {metrics.memoryMB} MB
      </span>
      <span className="text-theme-muted">|</span>
      <span className="text-theme-secondary">
        {metrics.cacheUsed}/{metrics.cacheTotal}
      </span>
    </div>
  );
};
