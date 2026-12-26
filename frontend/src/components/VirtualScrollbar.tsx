import React, { useRef, useState } from 'react';
import { LOG_VIEWER } from '../constants';
import {
  MIN_SCROLLBAR_THUMB_SIZE,
  computeScrollbarThumb,
  scrollTopForThumbTop,
} from '../utils/scrollbar';

export interface VirtualScrollbarProps {
  /** 轨道长度（纵向为可视区高度） */
  trackSize: number;
  /** 滚动内容总高度（含底部留白） */
  scrollSize: number;
  /** 当前物理 scrollTop */
  scrollPosition: number;
  onScrollTo: (scrollTop: number) => void;
}

/**
 * 自绘纵向滚动条：滑块最短 44px（VS Code/OverlayScrollbars 同款最小滑块策略），
 * 拖动/轨道点击更新原生滚动容器的 scrollTop；原生滚轮/键盘滚动保持不变。
 */
export const VirtualScrollbar: React.FC<VirtualScrollbarProps> = ({
  trackSize,
  scrollSize,
  scrollPosition,
  onScrollTo,
}) => {
  const metrics = computeScrollbarThumb({
    trackSize,
    visibleSize: trackSize,
    scrollSize,
    scrollPosition,
    minThumbSize: MIN_SCROLLBAR_THUMB_SIZE,
  });
  const dragRef = useRef<{ startY: number; startScroll: number; pointerId: number } | null>(null);
  const [dragging, setDragging] = useState(false);

  const handleThumbPointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!metrics.needed || metrics.scrollRatio <= 0) return;
    e.preventDefault();
    e.stopPropagation();
    const el = e.currentTarget;
    if (typeof el.setPointerCapture === 'function') {
      try {
        el.setPointerCapture(e.pointerId);
      } catch {
        // 忽略指针捕获不可用（合成事件/旧浏览器）
      }
    }
    dragRef.current = {
      startY: e.clientY,
      startScroll: scrollPosition,
      pointerId: e.pointerId,
    };
    setDragging(true);
  };

  const handleThumbPointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    const drag = dragRef.current;
    if (!drag || metrics.scrollRatio <= 0) return;
    const deltaY = e.clientY - drag.startY;
    const next = Math.min(
      metrics.maxScroll,
      Math.max(0, drag.startScroll + deltaY / metrics.scrollRatio),
    );
    onScrollTo(next);
  };

  const handleThumbPointerEnd = (e: React.PointerEvent<HTMLDivElement>) => {
    const drag = dragRef.current;
    if (!drag) return;
    const el = e.currentTarget;
    if (typeof el.releasePointerCapture === 'function') {
      try {
        el.releasePointerCapture(drag.pointerId);
      } catch {
        // 忽略
      }
    }
    dragRef.current = null;
    setDragging(false);
  };

  const handleTrackPointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if (e.target !== e.currentTarget) return;
    if (!metrics.needed || metrics.scrollRatio <= 0) return;
    e.preventDefault();
    const rect = e.currentTarget.getBoundingClientRect();
    const clickY = e.clientY - rect.top;
    const targetThumbTop = Math.min(
      metrics.trackTravel,
      Math.max(0, clickY - metrics.thumbSize / 2),
    );
    onScrollTo(scrollTopForThumbTop(targetThumbTop, metrics));
  };

  return (
    <div
      role="scrollbar"
      aria-orientation="vertical"
      aria-valuemin={0}
      aria-valuemax={Math.round(metrics.maxScroll)}
      aria-valuenow={Math.round(Math.min(Math.max(scrollPosition, 0), metrics.maxScroll))}
      data-log-scrollbar="vertical"
      className="log-viewer-scrollbar log-viewer-custom-scrollbar"
      style={{ width: LOG_VIEWER.SCROLLBAR_WIDTH, height: trackSize }}
      onPointerDown={handleTrackPointerDown}
    >
      {metrics.needed && (
        <div
          data-log-scrollbar-thumb="true"
          data-dragging={dragging ? 'true' : undefined}
          className="log-viewer-scrollbar-thumb"
          style={{ height: metrics.thumbSize, top: metrics.thumbPosition }}
          onPointerDown={handleThumbPointerDown}
          onPointerMove={handleThumbPointerMove}
          onPointerUp={handleThumbPointerEnd}
          onPointerCancel={handleThumbPointerEnd}
        />
      )}
    </div>
  );
};
