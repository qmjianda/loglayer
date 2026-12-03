import { describe, expect, it } from 'vitest';
import { basename } from './index';

describe('basename', () => {
  it('处理尾斜杠路径', () => {
    expect(basename('/tmp/opencode/audit-ws/')).toBe('audit-ws');
    expect(basename('C:\\logs\\audit-ws\\')).toBe('audit-ws');
  });

  it('保留普通路径行为', () => {
    expect(basename('/tmp/a.log')).toBe('a.log');
    expect(basename('a.log')).toBe('a.log');
  });
});
