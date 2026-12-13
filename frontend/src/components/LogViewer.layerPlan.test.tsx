import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, render } from '@testing-library/react';
import { LayerType } from '../types';
import type { LogLayer } from '../types';

const { buildPlanSpy } = vi.hoisted(() => ({ buildPlanSpy: vi.fn() }));

vi.mock('../rendering/layerPlan', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../rendering/layerPlan')>();
  return {
    ...actual,
    buildLayerPlan: (layers: LogLayer[]) => {
      buildPlanSpy(layers);
      return actual.buildLayerPlan(layers);
    },
  };
});

vi.mock('../bridge_client', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../bridge_client')>();
  return { ...actual, readProcessedLines: vi.fn(async () => []) };
});

import { LogViewer } from './LogViewer';

afterEach(() => {
  cleanup();
  buildPlanSpy.mockClear();
});

describe('LogViewer 图层计划', () => {
  it('多行渲染只构建一次计划，layers 引用不变时不重建', () => {
    const layers: LogLayer[] = [
      {
        id: 'highlight',
        name: '高亮',
        type: LayerType.HIGHLIGHT,
        enabled: true,
        config: { query: 'ERROR' },
      },
    ];
    const props = {
      totalLines: 100,
      fileId: 'plan-file',
      searchQuery: '',
      searchConfig: { regex: false, caseSensitive: false, wholeWord: false },
      layers,
      onAddLayer: vi.fn(),
    };

    const { rerender } = render(<LogViewer {...props} />);
    expect(buildPlanSpy).toHaveBeenCalledTimes(1);

    rerender(<LogViewer {...props} />);
    expect(buildPlanSpy).toHaveBeenCalledTimes(1);
  });
});
