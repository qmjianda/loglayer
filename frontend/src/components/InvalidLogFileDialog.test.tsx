import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { InvalidLogFileDialog } from './InvalidLogFileDialog';
import type { TextInspection } from '../utils/invalidLogFile';

vi.mock('../bridge_client', () => ({
  fetchEncodings: vi.fn(),
  inspectTextFile: vi.fn(),
  startInvalidLogConversion: vi.fn(),
  getInvalidLogConversion: vi.fn(),
  cancelInvalidLogConversion: vi.fn(),
}));

import {
  cancelInvalidLogConversion,
  fetchEncodings,
  getInvalidLogConversion,
  inspectTextFile,
  startInvalidLogConversion,
} from '../bridge_client';

function makeInspection(overrides: Partial<TextInspection> = {}): TextInspection {
  return {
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
    policies: [
      {
        id: 'replace-invalid-nul-v1',
        label: '替换非法字节与 NUL',
        description: '非法字节替换为 U+FFFD，NUL 替换为 U+2400。',
        lossy: true,
      },
    ],
    candidateEncodings: [],
    preview: 'ERROR \ufffd\u2400\nINFO ok',
    previewTruncated: true,
    snapshot: {
      path: '/logs/bad.log',
      device: 1,
      inode: 2,
      size: 100,
      mtimeMs: 1000,
      cutoffByte: 100,
      sha256: 'a'.repeat(64),
    },
    ...overrides,
  };
}

function renderDialog(
  options: {
    inspection?: TextInspection;
    onOpenFile?: ReturnType<typeof vi.fn>;
    onClose?: ReturnType<typeof vi.fn>;
  } = {},
) {
  const inspection = options.inspection ?? makeInspection();
  const onOpenFile = options.onOpenFile ?? vi.fn();
  const onClose = options.onClose ?? vi.fn();
  const view = render(
    <InvalidLogFileDialog
      isOpen
      path="/logs/bad.log"
      fileName="bad.log"
      inspection={inspection}
      onClose={onClose}
      onOpenFile={onOpenFile}
    />,
  );
  return { inspection, onOpenFile, onClose, unmount: view.unmount };
}

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe('InvalidLogFileDialog', () => {
  it('默认选中策略并显示安全文本预览，提交后携带快照打开派生文件', async () => {
    vi.mocked(fetchEncodings).mockResolvedValue([]);
    vi.mocked(startInvalidLogConversion).mockResolvedValue({
      ok: true,
      operation: { operationId: 'conv-1', status: 'queued', progress: 0 },
    });
    vi.mocked(getInvalidLogConversion).mockResolvedValue({
      operationId: 'conv-1',
      status: 'succeeded',
      progress: 1,
      result: {
        ok: true,
        outputPath: '/logs/.loglayer/converted/converted-x.log',
        outputFile: 'converted-x.log',
      },
    });

    const { inspection, onOpenFile, onClose } = renderDialog();
    const preview = screen.getByTestId('invalid-log-preview');
    expect(preview.textContent).toContain('ERROR \ufffd\u2400');
    expect(preview.getAttribute('dir')).toBe('ltr');
    expect(screen.getByLabelText('转换策略')).toHaveProperty('value', 'replace-invalid-nul-v1');

    const convertButton = screen.getByRole('button', { name: '创建副本并打开' });
    expect((convertButton as HTMLButtonElement).disabled).toBe(false);
    fireEvent.click(convertButton);

    await waitFor(() => {
      expect(startInvalidLogConversion).toHaveBeenCalledWith(
        '/logs/bad.log',
        inspection,
        'replace-invalid-nul-v1',
      );
    });
    await waitFor(() => {
      expect(onOpenFile).toHaveBeenCalledWith(
        '/logs/.loglayer/converted/converted-x.log',
        'utf-8',
        'converted-x.log',
      );
    });
    expect(onClose).toHaveBeenCalled();
  });

  it('二进制文件展示可读字符串兜底策略并按该策略提交转换', async () => {
    vi.mocked(fetchEncodings).mockResolvedValue([]);
    vi.mocked(startInvalidLogConversion).mockResolvedValue({
      ok: true,
      operation: { operationId: 'conv-extract', status: 'queued', progress: 0 },
    });
    vi.mocked(getInvalidLogConversion).mockResolvedValue({
      operationId: 'conv-extract',
      status: 'succeeded',
      progress: 1,
      result: {
        ok: true,
        outputPath: '/logs/.loglayer/converted/converted-strings.log',
        outputFile: 'converted-strings.log',
      },
    });
    const binaryInspection = makeInspection({
      status: 'binary',
      invalidBytes: 226946,
      nulCount: 65156449,
      maxInvalidSpan: 19,
      convertible: true,
      policies: [
        {
          id: 'extract-printable-strings-v1',
          label: '提取可读字符串（兜底）',
          description: '类似 strings -a 提取可打印 ASCII 片段并逐行输出。',
          lossy: true,
        },
      ],
      preview: 'hello-token',
    });
    const { onOpenFile, onClose } = renderDialog({ inspection: binaryInspection });
    expect(screen.getByText('看起来是二进制文件')).toBeTruthy();
    const policySelect = screen.getByLabelText('转换策略');
    expect(policySelect).toHaveProperty('value', 'extract-printable-strings-v1');
    expect(screen.getByText(/类似 strings -a/)).toBeTruthy();
    expect(screen.getByText(/此操作有损/)).toBeTruthy();

    const convertButton = screen.getByRole('button', { name: '创建副本并打开' });
    expect((convertButton as HTMLButtonElement).disabled).toBe(false);
    fireEvent.click(convertButton);

    await waitFor(() => {
      expect(startInvalidLogConversion).toHaveBeenCalledWith(
        '/logs/bad.log',
        binaryInspection,
        'extract-printable-strings-v1',
      );
    });
    await waitFor(() => {
      expect(onOpenFile).toHaveBeenCalledWith(
        '/logs/.loglayer/converted/converted-strings.log',
        'utf-8',
        'converted-strings.log',
      );
    });
    expect(onClose).toHaveBeenCalled();
  });

  it('预览中的脚本与双向控制符按文本/转义显示且不执行', async () => {
    vi.mocked(fetchEncodings).mockResolvedValue([]);
    renderDialog({
      inspection: makeInspection({
        preview: '<script>alert(1)</script>\u202eERROR',
      }),
    });
    const preview = screen.getByTestId('invalid-log-preview');
    expect(preview.querySelector('script')).toBeNull();
    expect(preview.textContent).toContain('<script>alert(1)</script>');
    expect(preview.textContent).toContain('\\u202eERROR');
    expect(preview.textContent).not.toContain('\u202e');
  });

  it('取消/关闭对话框不发起转换请求', async () => {
    vi.mocked(fetchEncodings).mockResolvedValue([]);
    const { onClose } = renderDialog();
    const dialog = within(screen.getByTestId('invalid-log-file-dialog'));
    fireEvent.click(dialog.getByText('关闭'));
    expect(onClose).toHaveBeenCalledTimes(1);
    expect(startInvalidLogConversion).not.toHaveBeenCalled();
    expect(cancelInvalidLogConversion).not.toHaveBeenCalled();
  });

  it('切换编码重新检查为合法后直接打开原文件，不走转换', async () => {
    vi.mocked(fetchEncodings).mockResolvedValue([{ id: 'gbk', label: 'GBK' }]);
    vi.mocked(inspectTextFile).mockResolvedValue(
      makeInspection({
        status: 'valid',
        encoding: 'gbk',
        encodingLabel: 'GBK',
        requestedEncoding: 'gbk',
        convertible: false,
        policies: [],
        invalidBytes: 0,
        nulCount: 0,
      }),
    );
    const { onOpenFile, onClose } = renderDialog();
    const select = await screen.findByLabelText('选择编码');
    fireEvent.change(select, { target: { value: 'gbk' } });
    fireEvent.click(screen.getByRole('button', { name: '按所选编码重新检查' }));

    await waitFor(() => {
      expect(inspectTextFile).toHaveBeenCalledWith('/logs/bad.log', 'gbk');
    });
    await waitFor(() => {
      expect(onOpenFile).toHaveBeenCalledWith('/logs/bad.log', 'gbk', 'bad.log');
    });
    expect(onClose).toHaveBeenCalled();
    expect(startInvalidLogConversion).not.toHaveBeenCalled();
  });

  it('重新检查仍不匹配时展示推荐编码且不开放转换', async () => {
    vi.mocked(fetchEncodings).mockResolvedValue([{ id: 'gbk', label: 'GBK' }]);
    vi.mocked(inspectTextFile).mockResolvedValue(
      makeInspection({
        status: 'encoding_mismatch',
        convertible: false,
        policies: [],
        candidateEncodings: [{ id: 'gbk', label: 'GBK' }],
        recommendedEncoding: 'gbk',
      }),
    );
    renderDialog();
    fireEvent.change(screen.getByLabelText('选择编码'), { target: { value: 'utf-8' } });
    fireEvent.click(screen.getByRole('button', { name: '按所选编码重新检查' }));
    expect(await screen.findByText('推荐编码：gbk')).toBeTruthy();
    expect(
      (screen.getByRole('button', { name: '创建副本并打开' }) as HTMLButtonElement).disabled,
    ).toBe(true);
    expect(startInvalidLogConversion).not.toHaveBeenCalled();
  });

  it('转换中显示进度并可取消，取消后关闭轮询并提示原文件未修改', async () => {
    vi.mocked(fetchEncodings).mockResolvedValue([]);
    vi.mocked(startInvalidLogConversion).mockResolvedValue({
      ok: true,
      operation: { operationId: 'conv-2', status: 'queued', progress: 0 },
    });
    vi.mocked(getInvalidLogConversion).mockResolvedValue({
      operationId: 'conv-2',
      status: 'running',
      progress: 0.4,
    });
    vi.mocked(cancelInvalidLogConversion).mockResolvedValue({
      operationId: 'conv-2',
      status: 'cancelled',
      progress: 0.4,
    });
    renderDialog();
    fireEvent.click(screen.getByRole('button', { name: '创建副本并打开' }));
    const cancelButton = await screen.findByRole('button', { name: '取消转换' });
    await waitFor(() => expect(screen.getByText('40%')).toBeTruthy());
    fireEvent.click(cancelButton);
    await waitFor(() => {
      expect(cancelInvalidLogConversion).toHaveBeenCalledWith('conv-2');
    });
    expect(await screen.findByText('转换已取消，原文件未被修改')).toBeTruthy();
  });

  it('转换失败显示原因并允许重试', async () => {
    vi.mocked(fetchEncodings).mockResolvedValue([]);
    vi.mocked(startInvalidLogConversion).mockResolvedValue({
      ok: true,
      operation: { operationId: 'conv-3', status: 'queued', progress: 0 },
    });
    vi.mocked(getInvalidLogConversion)
      .mockResolvedValueOnce({
        operationId: 'conv-3',
        status: 'failed',
        progress: 0,
        code: 'source_changed',
        error: 'source was truncated since confirmation',
      })
      .mockResolvedValueOnce({
        operationId: 'conv-4',
        status: 'succeeded',
        progress: 1,
        result: { ok: true, outputPath: '/out/ok.log', outputFile: 'ok.log' },
      });
    vi.mocked(startInvalidLogConversion)
      .mockResolvedValueOnce({
        ok: true,
        operation: { operationId: 'conv-3', status: 'queued', progress: 0 },
      })
      .mockResolvedValueOnce({
        ok: true,
        operation: { operationId: 'conv-4', status: 'queued', progress: 0 },
      });

    const { onOpenFile } = renderDialog();
    fireEvent.click(screen.getByRole('button', { name: '创建副本并打开' }));
    expect(await screen.findByText('source was truncated since confirmation')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: '创建副本并打开' }));
    await waitFor(() => {
      expect(onOpenFile).toHaveBeenCalledWith('/out/ok.log', 'utf-8', 'ok.log');
    });
    expect(startInvalidLogConversion).toHaveBeenCalledTimes(2);
  });

  it('缺少快照或不可转换时禁用确认按钮', async () => {
    vi.mocked(fetchEncodings).mockResolvedValue([]);
    const { rerender } = render(
      <InvalidLogFileDialog
        isOpen
        path="/logs/bad.log"
        fileName="bad.log"
        inspection={makeInspection({ snapshot: null })}
        onClose={vi.fn()}
        onOpenFile={vi.fn()}
      />,
    );
    expect(
      (screen.getByRole('button', { name: '创建副本并打开' }) as HTMLButtonElement).disabled,
    ).toBe(true);
    rerender(
      <InvalidLogFileDialog
        isOpen
        path="/logs/bad.log"
        fileName="bad.log"
        inspection={makeInspection({ convertible: false, policies: [] })}
        onClose={vi.fn()}
        onOpenFile={vi.fn()}
      />,
    );
    expect(
      (screen.getByRole('button', { name: '创建副本并打开' }) as HTMLButtonElement).disabled,
    ).toBe(true);
  });

  it('按 Esc 关闭对话框且不发起转换请求', async () => {
    vi.mocked(fetchEncodings).mockResolvedValue([]);
    const { onClose } = renderDialog();
    await waitFor(() => expect(fetchEncodings).toHaveBeenCalled());
    fireEvent.keyDown(document.activeElement ?? document.body, {
      key: 'Escape',
      code: 'Escape',
    });
    await waitFor(() => expect(onClose).toHaveBeenCalled());
    expect(startInvalidLogConversion).not.toHaveBeenCalled();
  });

  it('关闭正在转换的对话框会请求取消后端操作', async () => {
    vi.mocked(fetchEncodings).mockResolvedValue([]);
    vi.mocked(startInvalidLogConversion).mockResolvedValue({
      ok: true,
      operation: { operationId: 'conv-5', status: 'queued', progress: 0 },
    });
    vi.mocked(getInvalidLogConversion).mockResolvedValue({
      operationId: 'conv-5',
      status: 'running',
      progress: 0.1,
    });
    vi.mocked(cancelInvalidLogConversion).mockResolvedValue({
      operationId: 'conv-5',
      status: 'cancelled',
      progress: 0.1,
    });
    const { onClose } = renderDialog();
    fireEvent.click(screen.getByRole('button', { name: '创建副本并打开' }));
    await screen.findByRole('button', { name: '取消转换' });
    const dialog = within(screen.getByTestId('invalid-log-file-dialog'));
    fireEvent.click(dialog.getByRole('button', { name: '关闭' }));
    await waitFor(() => {
      expect(cancelInvalidLogConversion).toHaveBeenCalledWith('conv-5');
    });
    expect(onClose).toHaveBeenCalled();
  });

  it('关闭对话框后迟到的重新检查结果不再打开文件或重复关闭', async () => {
    vi.mocked(fetchEncodings).mockResolvedValue([{ id: 'gbk', label: 'GBK' }]);
    let resolveRecheck!: (value: TextInspection) => void;
    vi.mocked(inspectTextFile).mockReturnValue(
      new Promise((resolve) => {
        resolveRecheck = resolve;
      }),
    );
    const { onOpenFile, onClose } = renderDialog();
    const select = await screen.findByLabelText('选择编码');
    fireEvent.change(select, { target: { value: 'gbk' } });
    fireEvent.click(screen.getByRole('button', { name: '按所选编码重新检查' }));
    await waitFor(() => expect(inspectTextFile).toHaveBeenCalledWith('/logs/bad.log', 'gbk'));

    const dialog = within(screen.getByTestId('invalid-log-file-dialog'));
    fireEvent.click(dialog.getAllByRole('button', { name: '关闭' })[0]);
    expect(onClose).toHaveBeenCalledTimes(1);

    resolveRecheck(
      makeInspection({
        status: 'valid',
        encoding: 'gbk',
        encodingLabel: 'GBK',
        requestedEncoding: 'gbk',
        convertible: false,
        policies: [],
        invalidBytes: 0,
        nulCount: 0,
      }),
    );
    await waitFor(() => expect(inspectTextFile).toHaveBeenCalled());
    await Promise.resolve();
    await Promise.resolve();
    expect(onOpenFile).not.toHaveBeenCalled();
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it('关闭/卸载对话框后迟到的转换启动结果会取消后端操作且不轮询', async () => {
    vi.mocked(fetchEncodings).mockResolvedValue([]);
    let resolveStart!: (value: Awaited<ReturnType<typeof startInvalidLogConversion>>) => void;
    vi.mocked(startInvalidLogConversion).mockReturnValue(
      new Promise((resolve) => {
        resolveStart = resolve;
      }),
    );
    vi.mocked(cancelInvalidLogConversion).mockResolvedValue({
      operationId: 'conv-late',
      status: 'cancelled',
      progress: 0,
    });
    const { onOpenFile, onClose } = renderDialog();
    fireEvent.click(screen.getByRole('button', { name: '创建副本并打开' }));
    await waitFor(() => expect(startInvalidLogConversion).toHaveBeenCalled());
    const dialog = within(screen.getByTestId('invalid-log-file-dialog'));
    fireEvent.click(dialog.getAllByRole('button', { name: '关闭' })[0]);
    expect(onClose).toHaveBeenCalledTimes(1);

    resolveStart({
      ok: true,
      operation: { operationId: 'conv-late', status: 'queued', progress: 0 },
    });
    await waitFor(() => {
      expect(cancelInvalidLogConversion).toHaveBeenCalledWith('conv-late');
    });
    await Promise.resolve();
    await Promise.resolve();
    expect(getInvalidLogConversion).not.toHaveBeenCalled();
    expect(onOpenFile).not.toHaveBeenCalled();
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it('卸载对话框后迟到的转换启动结果同样取消后端操作且不轮询', async () => {
    vi.mocked(fetchEncodings).mockResolvedValue([]);
    let resolveStart!: (value: Awaited<ReturnType<typeof startInvalidLogConversion>>) => void;
    vi.mocked(startInvalidLogConversion).mockReturnValue(
      new Promise((resolve) => {
        resolveStart = resolve;
      }),
    );
    vi.mocked(cancelInvalidLogConversion).mockResolvedValue({
      operationId: 'conv-unmounted',
      status: 'cancelled',
      progress: 0,
    });
    const { onOpenFile, unmount } = renderDialog();
    fireEvent.click(screen.getByRole('button', { name: '创建副本并打开' }));
    await waitFor(() => expect(startInvalidLogConversion).toHaveBeenCalled());
    unmount();

    resolveStart({
      ok: true,
      operation: { operationId: 'conv-unmounted', status: 'queued', progress: 0 },
    });
    await waitFor(() => {
      expect(cancelInvalidLogConversion).toHaveBeenCalledWith('conv-unmounted');
    });
    await Promise.resolve();
    await Promise.resolve();
    expect(getInvalidLogConversion).not.toHaveBeenCalled();
    expect(onOpenFile).not.toHaveBeenCalled();
  });

  it('取消请求在途时关闭对话框不会重复发送取消请求', async () => {
    vi.mocked(fetchEncodings).mockResolvedValue([]);
    vi.mocked(startInvalidLogConversion).mockResolvedValue({
      ok: true,
      operation: { operationId: 'conv-6', status: 'queued', progress: 0 },
    });
    vi.mocked(getInvalidLogConversion).mockResolvedValue({
      operationId: 'conv-6',
      status: 'running',
      progress: 0.4,
    });
    let resolveCancel!: (value: Awaited<ReturnType<typeof cancelInvalidLogConversion>>) => void;
    vi.mocked(cancelInvalidLogConversion).mockReturnValue(
      new Promise((resolve) => {
        resolveCancel = resolve;
      }),
    );
    const { onClose } = renderDialog();
    fireEvent.click(screen.getByRole('button', { name: '创建副本并打开' }));
    const cancelButton = await screen.findByRole('button', { name: '取消转换' });
    await waitFor(() => expect(screen.getByText('40%')).toBeTruthy());
    fireEvent.click(cancelButton);
    await waitFor(() => expect(cancelInvalidLogConversion).toHaveBeenCalledTimes(1));
    const dialog = within(screen.getByTestId('invalid-log-file-dialog'));
    fireEvent.click(dialog.getByRole('button', { name: '关闭' }));
    expect(cancelInvalidLogConversion).toHaveBeenCalledTimes(1);
    resolveCancel({ operationId: 'conv-6', status: 'cancelled', progress: 0.4 });
    await Promise.resolve();
    await Promise.resolve();
    expect(onClose).toHaveBeenCalledTimes(1);
  });
});
