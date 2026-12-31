import { StrictMode, type ReactNode } from 'react';
import { act, renderHook } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { openFileDetailed } from '../bridge_client';
import { mergeFileLoaded, useFileManagement } from './useFileManagement';
import type { TextInspection } from '../utils/invalidLogFile';

vi.mock('../bridge_client', () => ({
  openFile: vi.fn().mockResolvedValue(true),
  openFileDetailed: vi.fn(),
  closeFile: vi.fn().mockResolvedValue(undefined),
  selectFiles: vi.fn().mockResolvedValue([]),
  selectFolder: vi.fn().mockResolvedValue(''),
  listLogsInFolder: vi.fn().mockResolvedValue([]),
}));

const inspection: TextInspection = {
  schemaVersion: 1,
  status: 'invalid_text',
  encoding: 'utf-8',
  encodingLabel: 'UTF-8',
  requestedEncoding: 'utf-8',
  invalidBytes: 1,
  nulCount: 1,
  maxInvalidSpan: 1,
  samples: [],
  convertible: true,
  policies: [{ id: 'replace-invalid-nul-v1', label: '替换', description: '规则', lossy: true }],
  candidateEncodings: [],
  preview: 'ERROR \ufffd\u2400',
  previewTruncated: false,
  snapshot: {
    path: '/logs/bad.log',
    device: 1,
    inode: 2,
    size: 10,
    mtimeMs: 1,
    cutoffByte: 10,
    sha256: 'c'.repeat(64),
  },
};

const strictWrapper = ({ children }: { children: ReactNode }) => (
  <StrictMode>{children}</StrictMode>
);

beforeEach(() => {
  vi.mocked(openFileDetailed).mockReset();
});

describe('useFileManagement 非法日志打开流程', () => {
  it('非法文件不留在工作区、不抢占当前文件并暴露检查结果', async () => {
    vi.mocked(openFileDetailed).mockResolvedValue({
      ok: false,
      code: 'invalid_text_file',
      status: 'invalid_text',
      inspection,
    });
    const { result } = renderHook(() => useFileManagement(), { wrapper: strictWrapper });

    await act(async () => {
      result.current.addNewFiles([{ name: 'bad.log', path: '/logs/bad.log' }], true);
      await Promise.resolve();
      await Promise.resolve();
    });

    expect(result.current.files).toHaveLength(0);
    expect(result.current.activeFileId).toBeNull();
    expect(result.current.invalidLogFile).toMatchObject({
      path: '/logs/bad.log',
      name: 'bad.log',
      inspection,
    });
    expect(result.current.loadingFileIds.size).toBe(0);

    act(() => result.current.clearInvalidLogFile());
    expect(result.current.invalidLogFile).toBeNull();
  });

  it('已有当前文件时非法打开保留原激活文件与列表', async () => {
    vi.mocked(openFileDetailed).mockResolvedValue({
      ok: false,
      code: 'binary_file',
      status: 'binary',
      inspection: {
        ...inspection,
        status: 'binary',
        convertible: true,
        policies: [
          {
            id: 'extract-printable-strings-v1',
            label: '提取可读字符串（兜底）',
            description: '规则',
            lossy: true,
          },
        ],
      },
    });
    const { result } = renderHook(() => useFileManagement(), { wrapper: strictWrapper });

    act(() => {
      result.current.setFiles([
        {
          id: 'existing',
          name: 'ok.log',
          path: '/logs/ok.log',
          size: 12,
          lineCount: 1,
          rawCount: 1,
          layers: [],
          isBridged: true,
          wasOpen: true,
        },
      ]);
      result.current.setActiveFileId('existing');
    });

    await act(async () => {
      result.current.addNewFiles([{ name: 'blob.bin', path: '/logs/blob.bin' }], true);
      await Promise.resolve();
      await Promise.resolve();
    });

    expect(result.current.files.map((file) => file.id)).toEqual(['existing']);
    expect(result.current.activeFileId).toBe('existing');
    expect(result.current.invalidLogFile?.inspection.status).toBe('binary');
  });

  it('激活已有文件时非法结果恢复原激活文件与 wasOpen 状态', async () => {
    vi.mocked(openFileDetailed).mockResolvedValue({
      ok: false,
      code: 'invalid_text_file',
      status: 'invalid_text',
      inspection,
    });
    const { result } = renderHook(() => useFileManagement(), { wrapper: strictWrapper });
    act(() => {
      result.current.setFiles([
        {
          id: 'f1',
          name: 'a.log',
          path: '/logs/a.log',
          size: 10,
          lineCount: 1,
          rawCount: 1,
          layers: [],
          isBridged: true,
          wasOpen: true,
        },
        {
          id: 'f2',
          name: 'bad.log',
          path: '/logs/bad.log',
          size: 10,
          lineCount: 0,
          rawCount: 0,
          layers: [],
          isBridged: true,
          wasOpen: false,
        },
      ]);
      result.current.setActiveFileId('f1');
    });

    await act(async () => {
      result.current.handleFileActivate('f2');
      await Promise.resolve();
      await Promise.resolve();
    });

    expect(result.current.activeFileId).toBe('f1');
    expect(result.current.files.find((file) => file.id === 'f2')?.wasOpen).toBe(false);
    expect(result.current.invalidLogFile?.path).toBe('/logs/bad.log');
    expect(result.current.loadingFileIds.size).toBe(0);
  });

  it('确认转换后以 utf-8 打开派生文件并透传编码', async () => {
    vi.mocked(openFileDetailed).mockResolvedValue({ ok: true });
    const { result } = renderHook(() => useFileManagement(), { wrapper: strictWrapper });
    await act(async () => {
      result.current.addNewFiles(
        [
          {
            name: 'converted-x.log',
            path: '/logs/.loglayer/converted/converted-x.log',
            encoding: 'utf-8',
          },
        ],
        true,
      );
      await Promise.resolve();
    });
    const id = result.current.files[0]?.id;
    expect(id).toBeTruthy();
    expect(openFileDetailed).toHaveBeenCalledWith(
      id,
      '/logs/.loglayer/converted/converted-x.log',
      'utf-8',
    );
    expect(result.current.invalidLogFile).toBeNull();
  });

  it('普通打开失败不弹非法对话框但清理 loading', async () => {
    const consoleError = vi.spyOn(console, 'error').mockImplementation(() => {});
    try {
      vi.mocked(openFileDetailed).mockResolvedValue({
        ok: false,
        code: 'file_not_found',
        status: 'not_found',
      });
      const { result } = renderHook(() => useFileManagement(), { wrapper: strictWrapper });
      await act(async () => {
        result.current.addNewFiles([{ name: 'missing.log', path: '/logs/missing.log' }], true);
        await Promise.resolve();
        await Promise.resolve();
      });
      expect(result.current.invalidLogFile).toBeNull();
      expect(result.current.loadingFileIds.size).toBe(0);
    } finally {
      consoleError.mockRestore();
    }
  });
});

describe('mergeFileLoaded 转换来源元数据', () => {
  const info = {
    name: 'converted-x.log',
    size: 20,
    lineCount: 2,
    path: '/logs/.loglayer/converted/converted-x.log',
    encoding: 'utf-8',
    encodingLabel: 'UTF-8',
    encodingSource: 'detected',
  };

  it('写入并保留 isConverted 与 convertedFrom', () => {
    const next = mergeFileLoaded(
      [],
      'new-id',
      {
        ...info,
        isConverted: true,
        convertedFrom: {
          sourcePath: '/logs/bad.log',
          sourceName: 'bad.log',
          policyId: 'replace-invalid-nul-v1',
        },
      },
      true,
    );
    expect(next[0].isConverted).toBe(true);
    expect(next[0].convertedFrom?.sourcePath).toBe('/logs/bad.log');

    const updated = mergeFileLoaded(next, 'new-id', { ...info, lineCount: 3 });
    expect(updated[0].isConverted).toBe(true);
    expect(updated[0].convertedFrom?.sourceName).toBe('bad.log');
    expect(updated[0].encoding).toBe('utf-8');
  });

  it('缺少 convertedFrom 时不标记已转换', () => {
    const next = mergeFileLoaded([], 'new-id', { ...info, isConverted: true }, true);
    expect(next[0].isConverted).toBe(false);
    expect(next[0].convertedFrom).toBeUndefined();
  });
});
