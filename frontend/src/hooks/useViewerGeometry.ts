import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { LOG_VIEWER } from '../constants';
import { rememberScrollPosition } from '../utils/scrollMemory';
import { computeRenderWindow, computeScrollGeometry } from '../utils/viewerGeometry';
import { wheelDeltaToLogicalPx } from '../utils/wheelDelta';

interface UseViewerGeometryOptions {
  totalLines: number;
  lineHeight: number;
  scrollKey?: string;
}

/**
 * LogViewer 几何：容器测量、滚动状态、超大文件缩放与固定渲染窗口。
 * 返回的 windowStart 由窗口滑动 effect 维护，watch/fileId 逻辑可直接 setWindowStart。
 */
export function useViewerGeometry({ totalLines, lineHeight, scrollKey }: UseViewerGeometryOptions) {
  const containerRef = useRef<HTMLDivElement>(null);
  const viewportHeightRef = useRef(0);
  const [scrollTop, setScrollTop] = useState(0);
  const [viewportHeight, setViewportHeight] = useState(0);
  const [scrollbarWidth, setScrollbarWidth] = useState(0);
  const [windowStart, setWindowStart] = useState(0);
  const { SCROLL_MARGIN } = LOG_VIEWER;

  // 同步 viewportHeight 到 ref，供原生 scroll 监听读取
  useEffect(() => {
    viewportHeightRef.current = viewportHeight;
  }, [viewportHeight]);

  const measureViewport = useCallback(() => {
    const el = containerRef.current;
    if (!el) return;
    const h = el.clientHeight;
    if (h > 0) setViewportHeight(h);
    setScrollbarWidth(Math.max(0, el.offsetWidth - el.clientWidth));
  }, []);

  // === 尺寸监听：useLayoutEffect 同步测量确保 viewportHeight 立即可用 ===
  useLayoutEffect(() => {
    measureViewport();
    const handleResize = () => measureViewport();
    window.addEventListener('resize', handleResize);
    // ResizeObserver 跟踪后续尺寸变化
    let observer: ResizeObserver | null = null;
    if (typeof ResizeObserver !== 'undefined' && containerRef.current) {
      observer = new ResizeObserver(measureViewport);
      observer.observe(containerRef.current);
    }
    // 兜底：dockview 面板异步创建时，用 rAF+setTimeout 确保测量到
    const rafId = requestAnimationFrame(measureViewport);
    const timerId = setTimeout(measureViewport, 150);
    return () => {
      window.removeEventListener('resize', handleResize);
      observer?.disconnect();
      cancelAnimationFrame(rafId);
      clearTimeout(timerId);
    };
  }, [measureViewport]);

  // 行数/行高变化会改变滚动条出现与宽度：补测一次让 ruler 让出原生滚动条
  useLayoutEffect(() => {
    measureViewport();
  }, [totalLines, lineHeight, measureViewport]);

  // === 原生 scroll 监听：dockview 中 React onScroll 合成事件不可靠，
  // 改用原生 addEventListener 绑定容器，滚动事件经 rAF 同步到 state ===
  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    let rafId = 0;
    const onScroll = () => {
      if (rafId) return;
      rafId = requestAnimationFrame(() => {
        rafId = 0;
        const top = el.scrollTop;
        rememberScrollPosition(scrollKey, top);
        if (viewportHeightRef.current === 0) {
          const h = el.clientHeight;
          if (h > 0) setViewportHeight(h);
        }
        setScrollTop(top);
      });
    };
    el.addEventListener('scroll', onScroll, { passive: true });
    return () => {
      el.removeEventListener('scroll', onScroll);
      if (rafId) cancelAnimationFrame(rafId);
    };
  }, [scrollKey]);

  const {
    realTotalHeight,
    virtualTotalHeight,
    useScaling,
    maxPhysicalScroll,
    maxLogicalScroll,
    logicalScrollTop,
  } = computeScrollGeometry(totalLines, lineHeight, viewportHeight, scrollTop, SCROLL_MARGIN);

  const {
    topVisibleLine,
    visibleRows,
    windowBuffer,
    windowSize,
    maxWindowStart,
    desiredWindowStart,
  } = computeRenderWindow(totalLines, lineHeight, viewportHeight, logicalScrollTop);

  useEffect(() => {
    setWindowStart((prev) => {
      if (
        prev > maxWindowStart ||
        topVisibleLine < prev ||
        Math.min(totalLines, topVisibleLine + visibleRows + 1) > prev + windowSize ||
        Math.abs(desiredWindowStart - prev) >= windowBuffer * 0.5
      ) {
        return desiredWindowStart;
      }
      return prev;
    });
  }, [
    desiredWindowStart,
    maxWindowStart,
    topVisibleLine,
    totalLines,
    visibleRows,
    windowBuffer,
    windowSize,
  ]);

  // 滚动缩放（超大文件）下滚轮按逻辑行滚动，避免物理像素被缩放比放大；横向 shift+wheel 交原生
  useEffect(() => {
    const el = containerRef.current;
    if (!el || !useScaling) return;
    const onWheel = (e: WheelEvent) => {
      if (Math.abs(e.deltaY) <= Math.abs(e.deltaX)) return;
      e.preventDefault();
      const logicalPx = wheelDeltaToLogicalPx(e.deltaY, e.deltaMode, lineHeight, viewportHeight);
      const physicalPx =
        maxLogicalScroll > 0 ? (logicalPx * maxPhysicalScroll) / maxLogicalScroll : logicalPx;
      el.scrollTop = Math.max(0, Math.min(el.scrollTop + physicalPx, maxPhysicalScroll));
    };
    el.addEventListener('wheel', onWheel, { passive: false });
    return () => el.removeEventListener('wheel', onWheel);
  }, [useScaling, maxPhysicalScroll, maxLogicalScroll, lineHeight, viewportHeight]);

  const windowEnd = Math.min(totalLines, windowStart + windowSize);
  const itemCount = windowEnd - windowStart;

  return {
    containerRef,
    scrollTop,
    setScrollTop,
    viewportHeight,
    scrollbarWidth,
    measureViewport,
    windowStart,
    setWindowStart,
    windowEnd,
    itemCount,
    realTotalHeight,
    virtualTotalHeight,
    useScaling,
    maxPhysicalScroll,
    maxLogicalScroll,
    logicalScrollTop,
    topVisibleLine,
    visibleRows,
    windowBuffer,
    windowSize,
    maxWindowStart,
    desiredWindowStart,
  };
}
