import { afterEach, describe, expect, it, vi } from 'vitest';

vi.mock('../bridge_client', () => ({
  setFileEncodingDetailed: vi.fn(),
}));
vi.mock('../components/common/Toast', () => ({
  showToast: vi.fn(),
}));

import { setFileEncodingDetailed } from '../bridge_client';
import { showToast } from '../components/common/Toast';
import { changeFileEncoding, makeEncodingChangeHandler } from './encoding';

afterEach(() => {
  vi.mocked(setFileEncodingDetailed).mockReset();
  vi.mocked(showToast).mockReset();
});

describe('changeFileEncoding', () => {
  it('没有激活文件时直接返回 false', async () => {
    expect(await changeFileEncoding(null, 'gbk')).toBe(false);
    expect(setFileEncodingDetailed).not.toHaveBeenCalled();
    expect(showToast).not.toHaveBeenCalled();
  });

  it('成功切换编码时不弹错误提示', async () => {
    vi.mocked(setFileEncodingDetailed).mockResolvedValue({ ok: true });
    expect(await changeFileEncoding('f1', 'gbk')).toBe(true);
    expect(setFileEncodingDetailed).toHaveBeenCalledWith('f1', 'gbk');
    expect(showToast).not.toHaveBeenCalled();
  });

  it('编码不匹配时提示推荐编码', async () => {
    vi.mocked(setFileEncodingDetailed).mockResolvedValue({
      ok: false,
      code: 'encoding_mismatch',
      status: 'encoding_mismatch',
      inspection: {
        schemaVersion: 1,
        status: 'encoding_mismatch',
        encoding: 'utf-8',
        encodingLabel: 'UTF-8',
        requestedEncoding: 'utf-8',
        invalidBytes: 3,
        nulCount: 0,
        maxInvalidSpan: 1,
        samples: [],
        convertible: false,
        policies: [],
        candidateEncodings: [{ id: 'gbk', label: 'GBK' }],
        recommendedEncoding: 'gbk',
        preview: '',
        previewTruncated: false,
        snapshot: null,
      },
    });
    expect(await changeFileEncoding('f1', 'utf-8')).toBe(false);
    expect(showToast).toHaveBeenCalledWith(
      '编码不匹配',
      'error',
      expect.objectContaining({ description: '当前编码无法完整解码该文件，可改用推荐编码：GBK' }),
    );
  });

  it('后端拒绝非法文本切换时保留原编码提示', async () => {
    vi.mocked(setFileEncodingDetailed).mockResolvedValue({
      ok: false,
      code: 'invalid_text_file',
      status: 'invalid_text',
    });
    expect(await changeFileEncoding('f1', 'bad')).toBe(false);
    expect(showToast).toHaveBeenCalledWith(
      '编码切换失败',
      'error',
      expect.objectContaining({
        description: '文件包含非法字节或 NUL，已保留原编码；请重新检查文件或使用非法日志转换流程',
      }),
    );
  });

  it('请求异常时提示重试而不是抛错', async () => {
    vi.mocked(setFileEncodingDetailed).mockRejectedValue(new Error('network'));
    expect(await changeFileEncoding('f1', 'gbk')).toBe(false);
    expect(showToast).toHaveBeenCalledWith(
      '编码切换失败',
      'error',
      expect.objectContaining({ description: '请求失败，请稍后重试或检查后端连接' }),
    );
  });

  it('makeEncodingChangeHandler 绑定当前文件 id', async () => {
    vi.mocked(setFileEncodingDetailed).mockResolvedValue({ ok: true });
    const handler = makeEncodingChangeHandler('f2');
    await expect(handler('utf-16-le')).resolves.toBe(true);
    expect(setFileEncodingDetailed).toHaveBeenCalledWith('f2', 'utf-16-le');
  });
});
