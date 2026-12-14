import { setFileEncoding } from '../bridge_client';
import { showToast } from '../components/common/Toast';

/** 切换当前文件的编码，失败时弹出错误提示并返回 false。 */
export async function changeFileEncoding(
  activeFileId: string | null,
  encoding: string,
): Promise<boolean> {
  if (!activeFileId) return false;
  const ok = await setFileEncoding(activeFileId, encoding);
  if (!ok) {
    showToast('编码切换失败', 'error', {
      description: '不支持该编码，或文件已关闭',
    });
  }
  return ok;
}

/** 为当前激活文件创建编码切换处理器（供状态栏回调使用）。 */
export function makeEncodingChangeHandler(activeFileId: string | null) {
  return (encoding: string) => changeFileEncoding(activeFileId, encoding);
}
