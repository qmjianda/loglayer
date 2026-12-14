export interface EncodingOption {
  value: string;
  label: string;
}

/** 与后端 loglayer.encoding.SUPPORTED_ENCODINGS 的 id/label 保持一致。 */
export const ENCODING_OPTIONS: EncodingOption[] = [
  { value: 'utf-8', label: 'UTF-8' },
  { value: 'utf-16-le', label: 'UTF-16 LE' },
  { value: 'utf-16-be', label: 'UTF-16 BE' },
  { value: 'gbk', label: 'GBK' },
  { value: 'gb18030', label: 'GB18030' },
  { value: 'big5', label: 'Big5' },
  { value: 'shift_jis', label: 'Shift_JIS' },
  { value: 'euc-jp', label: 'EUC-JP' },
  { value: 'euc-kr', label: 'EUC-KR' },
  { value: 'windows-1252', label: 'Windows-1252' },
  { value: 'windows-1251', label: 'Windows-1251' },
];

export const AUTO_ENCODING_VALUE = 'auto';

export function encodingSourceLabel(source?: string): string {
  switch (source) {
    case 'user':
      return '手动选择';
    case 'bom':
      return 'BOM 检测';
    case 'detected':
      return '自动检测';
    case 'utf-16':
      return '自动检测';
    case 'utf-8':
      return '自动检测';
    case 'fallback':
      return '默认';
    default:
      return '自动检测';
  }
}
