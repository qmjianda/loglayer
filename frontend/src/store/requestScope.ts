/**
 * 集中式异步请求新鲜度协调。
 *
 * 替代各 hook 自行维护的 requestSeq / activeFileIdRef / cancelled 标志：
 * - 同一 scope 内每次 `beginRequest` 都会使旧请求失效（仅最新请求结果可应用）；
 * - 上下文（文件/面板/查询/工作区等）变化或 scope 失效（卸载/取消）时，在途请求立即过期；
 * - 仅保存纯协调状态，不承载业务快照（业务状态在 `workspaceProjection`）。
 */

import { useEffect } from 'react';

export interface RequestToken {
  readonly scope: string;
  readonly generation: number;
  readonly context: string;
}

interface ScopeEntry {
  context: string;
  generation: number;
}

const scopes = new Map<string, ScopeEntry>();

function bump(scope: string, context: string): ScopeEntry {
  const current = scopes.get(scope);
  const next: ScopeEntry = {
    context,
    generation: (current?.generation ?? 0) + 1,
  };
  scopes.set(scope, next);
  return next;
}

/** 绑定当前上下文；上下文变化时立即让该 scope 的在途请求过期。 */
export function bindRequestContext(scope: string, context: string): void {
  const current = scopes.get(scope);
  if (!current) {
    scopes.set(scope, { context, generation: 1 });
    return;
  }
  if (current.context === context) return;
  bump(scope, context);
}

/** 作废某个 scope 的全部在途请求（如用户操作取消恢复、组件卸载）。 */
export function invalidateRequestScope(scope: string): void {
  const current = scopes.get(scope);
  bump(scope, current?.context ?? '');
}

/** 发起一次最新请求：旧 token 全部过期。 */
export function beginRequest(scope: string, context?: string): RequestToken {
  const current = scopes.get(scope);
  const effectiveContext = context ?? current?.context ?? '';
  const entry = bump(scope, effectiveContext);
  return { scope, generation: entry.generation, context: entry.context };
}

/** 请求结果返回时检查是否仍属于当前上下文且未被更新请求/取消替代。 */
export function isRequestCurrent(token: RequestToken | null | undefined): boolean {
  if (!token) return false;
  const entry = scopes.get(token.scope);
  return !!entry && entry.generation === token.generation && entry.context === token.context;
}

/** 渲染期绑定上下文，卸载时作废该 scope，避免卸载后迟到响应写状态。 */
export function useRequestScope(scope: string, context: string): void {
  bindRequestContext(scope, context);
  // 延迟导入避免测试环境额外初始化问题（React 已在依赖中）。
  useEffect(() => {
    return () => {
      invalidateRequestScope(scope);
    };
  }, [scope]);
}

/** 测试辅助：清空全局 scope。 */
export function resetRequestScopesForTests(): void {
  scopes.clear();
}
