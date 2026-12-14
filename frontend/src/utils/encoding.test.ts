import { afterEach, describe, expect, it, vi } from 'vitest';

vi.mock('../bridge_client', () => ({
  setFileEncoding: vi.fn(),
}));
vi.mock('../components/common/Toast', () => ({
  showToast: vi.fn(),
}));

import { setFileEncoding } from '../bridge_client';
import { showToast } from '../components/common/Toast';
import { changeFileEncoding, makeEncodingChangeHandler } from './encoding';

afterEach(() => {
  vi.mocked(setFileEncoding).mockReset();
  vi.mocked(showToast).mockReset();
});

describe('changeFileEncoding', () => {
  it('没有激活文件时直接返回 false', async () => {
    expect(await changeFileEncoding(null, 'gbk')).toBe(false);
    expect(setFileEncoding).not.toHaveBeenCalled();
    expect(showToast).not.toHaveBeenCalled();
  });

  it('成功切换编码时不弹错误提示', async () => {
    vi.mocked(setFileEncoding).mockResolvedValue(true);
    expect(await changeFileEncoding('f1', 'gbk')).toBe(true);
    expect(setFileEncoding).toHaveBeenCalledWith('f1', 'gbk');
    expect(showToast).not.toHaveBeenCalled();
  });

  it('后端拒绝切换时显示错误提示', async () => {
    vi.mocked(setFileEncoding).mockResolvedValue(false);
    expect(await changeFileEncoding('f1', 'bad')).toBe(false);
    expect(showToast).toHaveBeenCalledWith(
      '编码切换失败',
      'error',
      expect.objectContaining({ description: '不支持该编码，或文件已关闭' }),
    );
  });

  it('makeEncodingChangeHandler 绑定当前文件 id', async () => {
    vi.mocked(setFileEncoding).mockResolvedValue(true);
    const handler = makeEncodingChangeHandler('f2');
    await expect(handler('utf-16-le')).resolves.toBe(true);
    expect(setFileEncoding).toHaveBeenCalledWith('f2', 'utf-16-le');
  });
});
