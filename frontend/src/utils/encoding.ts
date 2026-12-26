import { setFileEncodingDetailed } from '../bridge_client';
import { showToast } from '../components/common/Toast';
import type { OpenFileDetailedResult } from './invalidLogFile';

function recommendationLabel(result: OpenFileDetailedResult): string | undefined {
  const inspection = result.inspection;
  if (!inspection?.recommendedEncoding) return undefined;
  return (
    inspection.candidateEncodings.find((option) => option.id === inspection.recommendedEncoding)
      ?.label || inspection.recommendedEncoding
  );
}

function describeEncodingFailure(result: OpenFileDetailedResult): string {
  if (result.status === 'encoding_mismatch') {
    const recommended = recommendationLabel(result);
    return recommended
      ? `当前编码无法完整解码该文件，可改用推荐编码：${recommended}`
      : '当前编码无法完整解码该文件，请改选匹配的编码';
  }
  if (result.status === 'invalid_text') {
    return '文件包含非法字节或 NUL，已保留原编码；请重新检查文件或使用非法日志转换流程';
  }
  if (result.status === 'binary') {
    return '文件看起来是二进制，无法按文本编码切换';
  }
  return '不支持该编码，或文件已关闭';
}

/** 切换当前文件的编码，失败时弹出针对性提示并返回 false。 */
export async function changeFileEncoding(
  activeFileId: string | null,
  encoding: string,
): Promise<boolean> {
  if (!activeFileId) return false;
  try {
    const result = await setFileEncodingDetailed(activeFileId, encoding);
    if (result.ok) return true;
    const mismatch = result.status === 'encoding_mismatch';
    showToast(mismatch ? '编码不匹配' : '编码切换失败', 'error', {
      description: describeEncodingFailure(result),
    });
    return false;
  } catch {
    showToast('编码切换失败', 'error', {
      description: '请求失败，请稍后重试或检查后端连接',
    });
    return false;
  }
}

/** 为当前激活文件创建编码切换处理器（供状态栏回调使用）。 */
export function makeEncodingChangeHandler(activeFileId: string | null) {
  return (encoding: string) => changeFileEncoding(activeFileId, encoding);
}
