import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import * as Dialog from '@radix-ui/react-dialog';
import { AlertTriangle, FileWarning, RefreshCw, X } from 'lucide-react';
import { useDialogFocusReturn } from '../hooks/useDialogFocusReturn';
import {
  cancelInvalidLogConversion,
  fetchEncodings,
  getInvalidLogConversion,
  inspectTextFile,
  startInvalidLogConversion,
} from '../bridge_client';
import {
  formatPreviewText,
  type ConversionOperation,
  type EncodingOption,
  type TextInspection,
} from '../utils/invalidLogFile';

interface InvalidLogFileDialogProps {
  isOpen: boolean;
  path: string;
  fileName: string;
  inspection: TextInspection | null;
  onClose: () => void;
  onOpenFile: (path: string, encoding: string | undefined, name: string) => void;
}

const STATUS_LABELS: Record<TextInspection['status'], string> = {
  valid: '文本合法',
  encoding_mismatch: '编码不匹配',
  invalid_text: '含有非法字节或 NUL 字符',
  binary: '看起来是二进制文件',
};

function errorMessage(error: unknown): string {
  if (error instanceof Error) {
    const status = (error as { status?: unknown }).status;
    if (status === 403) return '只读模式或路径权限不足，无法执行该操作';
    if (error.message) return error.message;
  }
  return '请求失败，请重试';
}

function isActiveOperation(operation: ConversionOperation | null): boolean {
  return operation?.status === 'queued' || operation?.status === 'running';
}

export function InvalidLogFileDialog({
  isOpen,
  path,
  fileName,
  inspection,
  onClose,
  onOpenFile,
}: InvalidLogFileDialogProps) {
  const { captureReturnFocus, handleCloseAutoFocus } = useDialogFocusReturn();
  const [localInspection, setLocalInspection] = useState<TextInspection | null>(inspection);
  const [encodingOptions, setEncodingOptions] = useState<EncodingOption[]>([]);
  const [selectedEncoding, setSelectedEncoding] = useState(inspection?.encoding || 'utf-8');
  const [selectedPolicy, setSelectedPolicy] = useState(inspection?.policies[0]?.id || '');
  const [busy, setBusy] = useState<'recheck' | 'convert' | 'cancel' | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [operation, setOperation] = useState<ConversionOperation | null>(null);
  const pollTimerRef = useRef<number | null>(null);
  const activeOperationRef = useRef<string | null>(null);
  // 对话框上下文代次：关闭/卸载/切换检查结果后在途请求结果一律作废，避免迟到结果打开文件或遗留转换任务
  const sessionRef = useRef(0);

  useEffect(() => {
    if (!isOpen) return;
    let disposed = false;
    fetchEncodings()
      .then((options) => {
        if (!disposed) setEncodingOptions(options);
      })
      .catch(() => {
        // 编码列表不可用时仍可复查当前/候选编码
      });
    return () => {
      disposed = true;
    };
  }, [isOpen]);

  const clearPoll = useCallback(() => {
    if (pollTimerRef.current !== null) {
      window.clearTimeout(pollTimerRef.current);
      pollTimerRef.current = null;
    }
  }, []);

  const cancelActiveOperation = useCallback(async () => {
    const operationId = activeOperationRef.current;
    if (!operationId) return;
    activeOperationRef.current = null;
    try {
      await cancelInvalidLogConversion(operationId);
    } catch {
      // 关闭/取消不应因通知失败阻塞；后端操作仍有界并会收敛
    }
  }, []);

  useEffect(
    () => () => {
      sessionRef.current += 1;
      clearPoll();
      void cancelActiveOperation();
    },
    [cancelActiveOperation, clearPoll],
  );

  useEffect(() => {
    sessionRef.current += 1;
    clearPoll();
    void cancelActiveOperation();
    if (!isOpen || !inspection) {
      setLocalInspection(inspection);
      return;
    }
    setLocalInspection(inspection);
    setSelectedEncoding(inspection.encoding || 'utf-8');
    setSelectedPolicy(inspection.policies[0]?.id || '');
    setBusy(null);
    setError(null);
    setOperation(null);
  }, [inspection, isOpen, clearPoll, cancelActiveOperation]);

  const handleRequestClose = useCallback(() => {
    sessionRef.current += 1;
    clearPoll();
    void cancelActiveOperation();
    onClose();
  }, [cancelActiveOperation, clearPoll, onClose]);

  const pollOperation = useCallback(
    (operationId: string) => {
      const poll = async () => {
        try {
          const current = await getInvalidLogConversion(operationId);
          if (activeOperationRef.current !== operationId) return;
          setOperation(current);
          if (current.status === 'queued' || current.status === 'running') {
            pollTimerRef.current = window.setTimeout(poll, 250);
            return;
          }
          activeOperationRef.current = null;
          if (current.status === 'succeeded' && current.result?.ok && current.result.outputPath) {
            const outputPath = current.result.outputPath;
            const outputName = current.result.outputFile || `converted-${fileName}`;
            setBusy(null);
            onOpenFile(outputPath, 'utf-8', outputName);
            onClose();
            return;
          }
          setBusy(null);
          if (current.status === 'cancelled') {
            setError('转换已取消，原文件未被修改');
          } else {
            setError(current.error || '转换失败，原文件未被修改');
          }
        } catch (pollError) {
          if (activeOperationRef.current !== operationId) return;
          activeOperationRef.current = null;
          setBusy(null);
          setOperation(null);
          setError(errorMessage(pollError));
        }
      };
      void poll();
    },
    [fileName, onClose, onOpenFile],
  );

  const handleRecheck = useCallback(async () => {
    if (!selectedEncoding || busy) return;
    const token = sessionRef.current;
    setBusy('recheck');
    setError(null);
    try {
      const result = await inspectTextFile(path, selectedEncoding);
      if (token !== sessionRef.current) return;
      setLocalInspection(result);
      if (result.status === 'valid') {
        onOpenFile(path, result.encoding || selectedEncoding, fileName);
        onClose();
        return;
      }
      setSelectedPolicy(result.policies[0]?.id || '');
    } catch (recheckError) {
      if (token !== sessionRef.current) return;
      setError(errorMessage(recheckError));
    } finally {
      if (token === sessionRef.current) setBusy(null);
    }
  }, [busy, fileName, onClose, onOpenFile, path, selectedEncoding]);

  const handleConvert = useCallback(async () => {
    if (!localInspection || !selectedPolicy || busy) return;
    const token = sessionRef.current;
    setBusy('convert');
    setError(null);
    try {
      const started = await startInvalidLogConversion(path, localInspection, selectedPolicy);
      if (token !== sessionRef.current) {
        // 对话框已关闭/卸载但后端已受理：立即请求取消，避免遗留无人轮询的转换任务
        if (started.ok && started.operation) {
          void cancelInvalidLogConversion(started.operation.operationId).catch(() => {});
        }
        return;
      }
      if (!started.ok || !started.operation) {
        if (started.inspection) setLocalInspection(started.inspection);
        setBusy(null);
        setError(
          started.code === 'conversion_queue_full' ? '转换队列已满，请稍后再试' : '无法开始转换',
        );
        return;
      }
      activeOperationRef.current = started.operation.operationId;
      setOperation(started.operation);
      setBusy(null);
      pollOperation(started.operation.operationId);
    } catch (convertError) {
      if (token !== sessionRef.current) return;
      setBusy(null);
      setError(errorMessage(convertError));
    }
  }, [busy, localInspection, path, pollOperation, selectedPolicy]);

  const handleCancelConversion = useCallback(async () => {
    const currentOperation = operation;
    if (!isActiveOperation(currentOperation) || busy || !currentOperation) return;
    const token = sessionRef.current;
    const operationId = currentOperation.operationId;
    setBusy('cancel');
    clearPoll();
    // 先清空活动操作再发请求，避免关闭对话框时重复取消同一操作
    activeOperationRef.current = null;
    try {
      const cancelled = await cancelInvalidLogConversion(operationId);
      if (token !== sessionRef.current) return;
      setOperation(cancelled);
      setError('转换已取消，原文件未被修改');
    } catch (cancelError) {
      if (token !== sessionRef.current) return;
      // 取消失败时操作仍可能在后端运行，关闭/卸载仍应重试取消
      activeOperationRef.current = operationId;
      setError(errorMessage(cancelError));
    } finally {
      if (token === sessionRef.current) setBusy(null);
    }
  }, [busy, clearPoll, operation]);

  const encodingChoices = useMemo(() => {
    const map = new Map<string, string>();
    for (const option of encodingOptions) map.set(option.id, option.label);
    for (const option of localInspection?.candidateEncodings || []) {
      map.set(option.id, option.label);
    }
    if (localInspection) {
      map.set(localInspection.encoding, localInspection.encodingLabel);
    }
    return Array.from(map, ([id, label]) => ({ id, label }));
  }, [encodingOptions, localInspection]);

  if (!isOpen || !localInspection) return null;
  const converting = isActiveOperation(operation);
  const previewText = formatPreviewText(localInspection.preview || '');
  const canConvert =
    localInspection.convertible &&
    localInspection.snapshot !== null &&
    localInspection.policies.length > 0 &&
    !!selectedPolicy &&
    !converting &&
    busy === null;
  const selectedPolicyInfo = localInspection.policies.find((p) => p.id === selectedPolicy);

  return (
    <Dialog.Root
      open={isOpen}
      onOpenChange={(open) => {
        if (!open) handleRequestClose();
      }}
    >
      <Dialog.Portal>
        <Dialog.Overlay className="fixed inset-0 z-[100] bg-black/50" />
        <Dialog.Content
          aria-modal="true"
          className="fixed left-1/2 top-1/2 z-[100] flex max-h-[86vh] w-[720px] max-w-[calc(100vw-2rem)] -translate-x-1/2 -translate-y-1/2 flex-col overflow-hidden rounded-lg border border-theme-default bg-theme-surface text-theme-primary shadow-2xl focus:outline-none"
          data-testid="invalid-log-file-dialog"
          onOpenAutoFocus={captureReturnFocus}
          onCloseAutoFocus={handleCloseAutoFocus}
        >
          <div className="flex items-center justify-between border-b border-theme-subtle px-4 py-3 shrink-0">
            <div className="flex min-w-0 items-center gap-2">
              <FileWarning size={18} className="shrink-0 text-theme-warning" />
              <div className="min-w-0">
                <Dialog.Title asChild>
                  <h2 className="text-sm font-semibold text-theme-primary">无法打开日志文件</h2>
                </Dialog.Title>
                <Dialog.Description asChild>
                  <p className="mt-0.5 truncate text-[11px] text-theme-muted">{fileName || path}</p>
                </Dialog.Description>
              </div>
            </div>
            <button
              type="button"
              aria-label="关闭"
              className="cursor-pointer rounded p-1 text-theme-muted hover:bg-theme-hover hover:text-theme-primary"
              onClick={handleRequestClose}
            >
              <X size={16} />
            </button>
          </div>

          <div className="flex-1 overflow-y-auto px-4 py-3 text-xs space-y-4">
            <div className="rounded border border-theme-warning/30 bg-theme-warning/10 p-3">
              <p className="font-medium text-theme-warning">
                {STATUS_LABELS[localInspection.status]}
              </p>
              <p className="mt-1 text-theme-secondary">
                检测到 {localInspection.invalidBytes} 个非法字节、{localInspection.nulCount} 个 NUL
                字符（最长连续 {localInspection.maxInvalidSpan} 字节）。原文件不会被修改。
              </p>
              <dl className="mt-2 grid grid-cols-2 gap-x-4 gap-y-1 text-[11px] text-theme-muted">
                <div>当前按：{localInspection.encodingLabel}</div>
                <div>请求编码：{localInspection.requestedEncoding}</div>
              </dl>
            </div>

            <section>
              <h3 className="mb-1 font-medium text-theme-primary">
                文本预览（只读，按不可信文本显示）
              </h3>
              <pre
                dir="ltr"
                data-testid="invalid-log-preview"
                className="max-h-40 overflow-auto whitespace-pre-wrap break-all rounded border border-theme-subtle bg-theme-base p-2 font-mono text-[11px] text-theme-secondary"
              >
                {previewText || '（无可显示预览）'}
              </pre>
              {localInspection.previewTruncated && (
                <p className="mt-1 text-[11px] text-theme-muted">预览仅显示文件开头片段。</p>
              )}
            </section>

            <section className="rounded border border-theme-subtle p-3 space-y-2">
              <h3 className="font-medium text-theme-primary">先尝试其他编码</h3>
              <p className="text-theme-muted">
                若文件实际使用其他编码，重新检查通过后会直接打开原文件，不创建转换副本。
              </p>
              <div className="flex flex-wrap items-center gap-2">
                <label className="sr-only" htmlFor="invalid-log-encoding">
                  选择编码
                </label>
                <select
                  id="invalid-log-encoding"
                  value={selectedEncoding}
                  disabled={converting || busy !== null}
                  onChange={(event) => setSelectedEncoding(event.target.value)}
                  className="rounded border border-theme-default bg-theme-surface px-2 py-1 text-theme-primary"
                >
                  {encodingChoices.map((option) => (
                    <option key={option.id} value={option.id}>
                      {option.label}
                    </option>
                  ))}
                </select>
                <button
                  type="button"
                  disabled={converting || busy !== null}
                  onClick={() => void handleRecheck()}
                  className="inline-flex cursor-pointer items-center gap-1 rounded border border-theme-default px-2 py-1 hover:bg-theme-hover disabled:cursor-not-allowed disabled:opacity-50"
                >
                  <RefreshCw size={13} />
                  {busy === 'recheck' ? '检查中…' : '按所选编码重新检查'}
                </button>
                {localInspection.recommendedEncoding && (
                  <button
                    type="button"
                    disabled={converting || busy !== null}
                    className="cursor-pointer text-theme-accent-text hover:underline disabled:cursor-not-allowed disabled:opacity-50"
                    onClick={() => setSelectedEncoding(localInspection.recommendedEncoding!)}
                  >
                    推荐编码：{localInspection.recommendedEncoding}
                  </button>
                )}
              </div>
            </section>

            <section className="rounded border border-theme-subtle p-3 space-y-2">
              <h3 className="font-medium text-theme-primary">创建合法 UTF-8 转换副本</h3>
              {localInspection.convertible ? (
                <>
                  <p className="text-theme-muted">
                    转换会在源文件同目录的 <code>.loglayer/converted/</code>{' '}
                    生成新的只读副本并完成校验， 原文件保持不变。
                  </p>
                  <div className="flex flex-wrap items-center gap-2">
                    <label htmlFor="invalid-log-policy" className="text-theme-secondary">
                      损坏字节处理策略
                    </label>
                    <select
                      id="invalid-log-policy"
                      value={selectedPolicy}
                      disabled={converting || busy !== null}
                      onChange={(event) => setSelectedPolicy(event.target.value)}
                      className="rounded border border-theme-default bg-theme-surface px-2 py-1 text-theme-primary"
                    >
                      {localInspection.policies.map((policy) => (
                        <option key={policy.id} value={policy.id}>
                          {policy.label}
                          {policy.lossy ? '（有损）' : ''}
                        </option>
                      ))}
                    </select>
                  </div>
                  {selectedPolicyInfo && (
                    <p className="flex gap-1 text-[11px] text-theme-muted">
                      <AlertTriangle size={13} className="mt-0.5 shrink-0 text-theme-warning" />
                      <span>
                        {selectedPolicyInfo.description}
                        {selectedPolicyInfo.lossy
                          ? ' 此操作属于有损替换，会改变部分字符；原始文件仍保留用于核对。'
                          : ''}
                      </span>
                    </p>
                  )}
                  {!localInspection.snapshot && (
                    <p className="text-theme-danger">缺少文件快照，无法安全绑定转换版本。</p>
                  )}
                </>
              ) : (
                <p className="text-theme-muted">
                  该文件被判为二进制或当前无法安全转换，不会创建副本；可尝试其他编码重新检查。
                </p>
              )}
            </section>

            {converting && operation && (
              <div className="space-y-1" aria-live="polite">
                <div className="flex items-center justify-between text-theme-secondary">
                  <span>{operation.status === 'queued' ? '等待转换…' : '正在生成并校验副本…'}</span>
                  <span>{Math.round(operation.progress * 100)}%</span>
                </div>
                <div className="h-1.5 overflow-hidden rounded bg-theme-subtle">
                  <div
                    className="h-full bg-theme-accent-strong transition-[width]"
                    style={{ width: `${Math.round(operation.progress * 100)}%` }}
                  />
                </div>
              </div>
            )}

            {error && (
              <p
                role="alert"
                className="rounded border border-theme-danger/30 bg-theme-danger/10 p-2 text-theme-danger"
              >
                {error}
              </p>
            )}
          </div>

          <div className="flex shrink-0 items-center justify-end gap-2 border-t border-theme-subtle px-4 py-3">
            {converting ? (
              <button
                type="button"
                disabled={busy !== null}
                onClick={() => void handleCancelConversion()}
                className="cursor-pointer rounded border border-theme-default px-3 py-1.5 hover:bg-theme-hover disabled:cursor-not-allowed disabled:opacity-50"
              >
                取消转换
              </button>
            ) : (
              <button
                type="button"
                onClick={handleRequestClose}
                className="cursor-pointer rounded border border-theme-default px-3 py-1.5 hover:bg-theme-hover"
              >
                关闭
              </button>
            )}
            <button
              type="button"
              disabled={!canConvert}
              onClick={() => void handleConvert()}
              className="cursor-pointer rounded bg-theme-accent-strong px-3 py-1.5 font-medium text-white hover:brightness-90 disabled:cursor-not-allowed disabled:opacity-50"
            >
              {busy === 'convert' ? '正在提交…' : '创建副本并打开'}
            </button>
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
