/**
 * 非法/乱码日志文件检查与转换结果的前端边界规范化。
 * 后端响应属于 unknown：只有校验后的字段才能进入 UI 状态或用于转换请求。
 */

export interface EncodingOption {
  id: string;
  label: string;
}

export interface TextConversionPolicy {
  id: string;
  label: string;
  description: string;
  lossy: boolean;
}

export interface LogFileSnapshot {
  path: string;
  device: number;
  inode: number;
  size: number;
  mtimeMs: number;
  cutoffByte: number;
  sha256: string;
}

export type TextInspectionStatus = 'valid' | 'encoding_mismatch' | 'invalid_text' | 'binary';

export interface TextInspection {
  schemaVersion: number;
  status: TextInspectionStatus;
  encoding: string;
  encodingLabel: string;
  requestedEncoding: string;
  encodingSource?: string;
  invalidBytes: number;
  nulCount: number;
  maxInvalidSpan: number;
  samples: string[];
  convertible: boolean;
  policies: TextConversionPolicy[];
  candidateEncodings: EncodingOption[];
  recommendedEncoding?: string;
  preview: string;
  previewTruncated: boolean;
  snapshot: LogFileSnapshot | null;
  reason?: string;
}

export type ConversionStatus = 'queued' | 'running' | 'succeeded' | 'cancelled' | 'failed';

export interface ConversionOperation {
  operationId: string;
  status: ConversionStatus;
  progress: number;
  fileId?: string;
  sourcePath?: string;
  encoding?: string;
  policyId?: string;
  result?: {
    ok: boolean;
    outputPath?: string;
    outputFile?: string;
    [key: string]: unknown;
  };
  error?: string;
  code?: string;
}

export interface StartConversionResult {
  ok: boolean;
  operation?: ConversionOperation;
  code?: string;
  status?: string;
  inspection?: TextInspection;
}

type UnknownRecord = Record<string, unknown>;

function asRecord(value: unknown): UnknownRecord | null {
  return value !== null && typeof value === 'object' && !Array.isArray(value)
    ? (value as UnknownRecord)
    : null;
}

function asString(value: unknown, fallback = ''): string {
  return typeof value === 'string' ? value : fallback;
}

function asFiniteNumber(value: unknown, fallback = 0): number {
  return typeof value === 'number' && Number.isFinite(value) ? value : fallback;
}

function asStringArray(value: unknown): string[] {
  return Array.isArray(value)
    ? value.filter((item): item is string => typeof item === 'string')
    : [];
}

export function normalizeEncodingOption(value: unknown): EncodingOption | null {
  const record = asRecord(value);
  if (!record) return null;
  const id = asString(record.id).trim();
  if (!id) return null;
  return { id, label: asString(record.label, id) };
}

export function normalizeEncodingOptions(value: unknown): EncodingOption[] {
  if (!Array.isArray(value)) return [];
  const seen = new Set<string>();
  const options: EncodingOption[] = [];
  for (const item of value) {
    const option = normalizeEncodingOption(item);
    if (!option || seen.has(option.id)) continue;
    seen.add(option.id);
    options.push(option);
  }
  return options;
}

function normalizePolicy(value: unknown): TextConversionPolicy | null {
  const record = asRecord(value);
  if (!record) return null;
  const id = asString(record.id).trim();
  if (!id) return null;
  return {
    id,
    label: asString(record.label, id),
    description: asString(record.description),
    lossy: record.lossy === true,
  };
}

function normalizeSnapshot(value: unknown): LogFileSnapshot | null {
  const record = asRecord(value);
  if (!record) return null;
  const sha256 = asString(record.sha256);
  const cutoffByte = asFiniteNumber(record.cutoffByte, -1);
  if (!/^[a-f0-9]{64}$/i.test(sha256) || cutoffByte < 0) return null;
  return {
    path: asString(record.path),
    device: asFiniteNumber(record.device, -1),
    inode: asFiniteNumber(record.inode, -1),
    size: asFiniteNumber(record.size, 0),
    mtimeMs: asFiniteNumber(record.mtimeMs, 0),
    cutoffByte,
    sha256,
  };
}

const INSPECTION_STATUSES = new Set<TextInspectionStatus>([
  'valid',
  'encoding_mismatch',
  'invalid_text',
  'binary',
]);

export function normalizeTextInspection(value: unknown): TextInspection | null {
  const record = asRecord(value);
  if (!record) return null;
  const status = asString(record.status) as TextInspectionStatus;
  if (!INSPECTION_STATUSES.has(status)) return null;
  const encoding = asString(record.encoding).trim();
  if (!encoding) return null;

  const policies = Array.isArray(record.policies)
    ? record.policies
        .map(normalizePolicy)
        .filter((item): item is TextConversionPolicy => item !== null)
    : [];
  const candidateEncodings = Array.isArray(record.candidateEncodings)
    ? normalizeEncodingOptions(record.candidateEncodings)
    : [];

  return {
    schemaVersion: asFiniteNumber(record.schemaVersion, 1),
    status,
    encoding,
    encodingLabel: asString(record.encodingLabel, encoding),
    requestedEncoding: asString(record.requestedEncoding, 'auto'),
    encodingSource: typeof record.encodingSource === 'string' ? record.encodingSource : undefined,
    invalidBytes: Math.max(0, asFiniteNumber(record.invalidBytes)),
    nulCount: Math.max(0, asFiniteNumber(record.nulCount)),
    maxInvalidSpan: Math.max(0, asFiniteNumber(record.maxInvalidSpan)),
    samples: asStringArray(record.samples),
    convertible: record.convertible === true,
    policies,
    candidateEncodings,
    recommendedEncoding:
      typeof record.recommendedEncoding === 'string' ? record.recommendedEncoding : undefined,
    preview: asString(record.preview),
    previewTruncated: record.previewTruncated === true,
    snapshot: normalizeSnapshot(record.snapshot),
    reason: typeof record.reason === 'string' ? record.reason : undefined,
  };
}

export interface OpenFileDetailedResult {
  ok: boolean;
  code?: string;
  status?: string;
  inspection?: TextInspection;
}

export function normalizeOpenFileResult(value: unknown): OpenFileDetailedResult {
  if (value === true) return { ok: true };
  if (value === false) return { ok: false, code: 'open_failed' };
  const record = asRecord(value);
  if (!record) return { ok: false, code: 'open_failed' };
  const inspection = normalizeTextInspection(record.inspection);
  return {
    ok: record.ok === true,
    code: asString(record.code) || undefined,
    status: asString(record.status) || undefined,
    inspection: inspection ?? undefined,
  };
}

const CONVERSION_STATUSES = new Set<ConversionStatus>([
  'queued',
  'running',
  'succeeded',
  'cancelled',
  'failed',
]);

export function normalizeConversionOperation(value: unknown): ConversionOperation | null {
  const record = asRecord(value);
  if (!record) return null;
  const operationId = asString(record.operationId).trim();
  const status = asString(record.status) as ConversionStatus;
  if (!operationId || !CONVERSION_STATUSES.has(status)) return null;
  const rawResult = asRecord(record.result);
  let result: ConversionOperation['result'];
  if (rawResult) {
    result = {
      ...rawResult,
      ok: rawResult.ok === true,
      outputPath: typeof rawResult.outputPath === 'string' ? rawResult.outputPath : undefined,
      outputFile: typeof rawResult.outputFile === 'string' ? rawResult.outputFile : undefined,
    };
  }
  return {
    operationId,
    status,
    progress: Math.min(1, Math.max(0, asFiniteNumber(record.progress))),
    fileId: typeof record.fileId === 'string' ? record.fileId : undefined,
    sourcePath: typeof record.sourcePath === 'string' ? record.sourcePath : undefined,
    encoding: typeof record.encoding === 'string' ? record.encoding : undefined,
    policyId: typeof record.policyId === 'string' ? record.policyId : undefined,
    result,
    error: typeof record.error === 'string' ? record.error : undefined,
    code: typeof record.code === 'string' ? record.code : undefined,
  };
}

export function formatPreviewText(text: string): string {
  let out = '';
  for (const ch of text) {
    const code = ch.codePointAt(0) ?? 0;
    if (ch === '\n' || ch === '\t') {
      out += ch;
      continue;
    }
    const isControl =
      code < 0x20 ||
      (code >= 0x7f && code <= 0x9f) ||
      code === 0x061c ||
      code === 0x200e ||
      code === 0x200f ||
      (code >= 0x202a && code <= 0x202e) ||
      (code >= 0x2066 && code <= 0x2069) ||
      code === 0x2028 ||
      code === 0x2029;
    if (isControl) {
      out +=
        code <= 0xff
          ? `\\x${code.toString(16).padStart(2, '0')}`
          : `\\u${code.toString(16).padStart(4, '0')}`;
      continue;
    }
    out += ch;
  }
  return out;
}

export function normalizeStartConversionResult(value: unknown): StartConversionResult {
  const record = asRecord(value);
  if (!record) return { ok: false, code: 'invalid_response' };
  return {
    ok: record.ok === true,
    operation: normalizeConversionOperation(record.operation) ?? undefined,
    code: asString(record.code) || undefined,
    status: asString(record.status) || undefined,
    inspection: normalizeTextInspection(record.inspection) ?? undefined,
  };
}
