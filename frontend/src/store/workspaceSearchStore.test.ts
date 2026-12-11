import { beforeEach, describe, expect, it } from 'vitest';
import { useWorkspaceSearchStore } from './workspaceSearchStore';

const result = {
  files: [
    {
      path: '/ws/a.log',
      name: 'a.log',
      matches: [{ line: 1, content: 'ERROR one' }],
    },
  ],
  total: 1,
  truncated: false,
};

beforeEach(() => {
  useWorkspaceSearchStore.getState().reset();
});

describe('workspaceSearchStore', () => {
  it('保留查询、配置与结果，供组件卸载后恢复', () => {
    const store = useWorkspaceSearchStore.getState();
    store.ensureRoot('/ws');
    store.setQuery('ERROR');
    store.setConfig({ regex: true, wholeWord: true });
    store.beginSearch('/ws', 'ERROR', {
      regex: true,
      caseSensitive: false,
      wholeWord: true,
      mode: 'highlight',
    });
    store.applyResult('/ws', result);

    const next = useWorkspaceSearchStore.getState();
    expect(next.query).toBe('ERROR');
    expect(next.config.regex).toBe(true);
    expect(next.config.wholeWord).toBe(true);
    expect(next.lastQuery).toBe('ERROR');
    expect(next.result?.total).toBe(1);
  });

  it('切换根目录时重置，旧结果不会串到新工作区', () => {
    const store = useWorkspaceSearchStore.getState();
    store.ensureRoot('/old');
    store.setQuery('ERROR');
    store.applyResult('/old', result);

    store.ensureRoot('/new');
    const next = useWorkspaceSearchStore.getState();
    expect(next.query).toBe('');
    expect(next.result).toBeNull();
    expect(next.lastQuery).toBe('');
  });

  it('忽略旧根目录的迟到结果', () => {
    const store = useWorkspaceSearchStore.getState();
    store.ensureRoot('/new');
    store.applyResult('/old', result);
    expect(useWorkspaceSearchStore.getState().result).toBeNull();
  });
});
