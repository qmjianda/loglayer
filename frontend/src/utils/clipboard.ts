/**
 * 剪贴板工具：优先 Clipboard API，失败时回退到临时 textarea。
 * 所有复制入口统一返回布尔结果，便于 UI 给出成功/失败反馈。
 */

import { showToast } from '../components/common/Toast';

export async function copyText(text: string): Promise<boolean> {
  if (!text) return false;

  if (typeof navigator !== 'undefined' && navigator.clipboard?.writeText) {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch {
      // 继续尝试回退路径（权限被拒、非安全上下文等）
    }
  }

  if (typeof document === 'undefined') return false;

  let textarea: HTMLTextAreaElement | null = null;
  try {
    textarea = document.createElement('textarea');
    textarea.value = text;
    textarea.setAttribute('readonly', '');
    textarea.style.position = 'fixed';
    textarea.style.top = '-1000px';
    textarea.style.opacity = '0';
    document.body.appendChild(textarea);
    textarea.select();
    textarea.setSelectionRange(0, text.length);
    const ok = typeof document.execCommand === 'function' && document.execCommand('copy');
    return Boolean(ok);
  } catch {
    return false;
  } finally {
    textarea?.remove();
  }
}

/** 复制并显示统一反馈；返回是否成功。 */
export async function copyTextWithFeedback(
  text: string,
  successMessage = '已复制',
  description?: string,
): Promise<boolean> {
  const ok = await copyText(text);
  if (ok) {
    showToast(successMessage, 'success', {
      description: description ?? `${text.length} 个字符`,
    });
  } else {
    showToast('复制失败', 'error', { description: '请检查浏览器剪贴板权限' });
  }
  return ok;
}
