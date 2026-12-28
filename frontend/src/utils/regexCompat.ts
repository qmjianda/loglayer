// 后端 Rust 正则与前端 JS RegExp 的宽松语法兼容层。
// 后端过滤/搜索/渲染使用 Rust regex；其中部分常用构造（内联标志 `(?i)`/`(?-i)`、
// `(?P<name>...)` 命名捕获组）在 JS 中语法不同或不存在，直接 `new RegExp` 会抛错，
// 导致合法查询在本地高亮回退/搜索高亮/校验路径静默失效。此模块集中做可证明等价的
// 转换；无法等价表示的构造返回 null，由调用方按错误隔离降级或宽松校验处理。

const JS_FLAG_ORDER = 'dgimsuvy';
const ADJUSTABLE_FLAGS = new Set(['i', 'm', 's']);

export interface JsRegexTranslation {
  source: string;
  flags: string;
}

function composeFlags(flags: Set<string>): string {
  let out = '';
  for (const flag of JS_FLAG_ORDER) {
    if (flags.has(flag)) out += flag;
  }
  return out;
}

/** 按 Rust 内联标志语法更新可调整的 i/m/s 状态；出现 JS 无法表达或非法标志时返回 null。 */
function applyFlagSpec(current: Set<string>, spec: string): Set<string> | null {
  if (!spec) return null;
  const next = new Set(current);
  const seen = new Set<string>();
  let negating = false;
  let negatedCount = 0;
  let positiveCount = 0;
  for (const ch of spec) {
    if (ch === '-') {
      if (negating) return null;
      negating = true;
      continue;
    }
    if (!ADJUSTABLE_FLAGS.has(ch)) {
      // Rust 的 x/U/u/R 标志无法在 JS 中精确等价表达（或语义不同），保守放弃转换。
      return null;
    }
    if (seen.has(ch)) return null;
    seen.add(ch);
    if (negating) {
      next.delete(ch);
      negatedCount += 1;
    } else {
      next.add(ch);
      positiveCount += 1;
    }
  }
  if (negating && negatedCount === 0) return null;
  if (positiveCount === 0 && negatedCount === 0) return null;
  return next;
}

function sameFlags(a: Set<string>, b: Set<string>): boolean {
  if (a.size !== b.size) return false;
  for (const flag of a) {
    if (!b.has(flag)) return false;
  }
  return true;
}

/**
 * 将后端合法的宽松正则转换为等价 JS 正则源码与标志。
 * 仅处理可证明等价的情形：
 * - 起始全局内联标志 `(?i)` / `(?-i)` 等（合并进 JS flags）
 * - 与当前有效标志一致的内联/作用域标志（直接移除/退化为 `(?:`）
 * - `(?P<name>...)` 命名捕获组 → JS `(?<name>...)`
 * 其余（中段改标志、作用域改标志、x/U/u/R 标志）返回 null。
 */
export function translateRustRegex(
  pattern: string,
  initialFlags: string,
): JsRegexTranslation | null {
  const flags = new Set<string>();
  for (const ch of initialFlags) {
    if (JS_FLAG_ORDER.includes(ch)) flags.add(ch);
  }
  let source = '';
  let index = 0;
  let inClass = false;
  let groupDepth = 0;
  let emitted = false;

  while (index < pattern.length) {
    const ch = pattern[index];
    if (ch === '\\') {
      source += pattern.slice(index, index + 2);
      index += 2;
      emitted = true;
      continue;
    }
    if (inClass) {
      if (ch === ']') inClass = false;
      source += ch;
      index += 1;
      continue;
    }
    if (ch === '[') {
      inClass = true;
      source += ch;
      index += 1;
      emitted = true;
      continue;
    }
    if (ch === '(' && pattern[index + 1] === '?') {
      if (pattern.startsWith('(?P<', index)) {
        source += '(?<';
        index += 4;
        groupDepth += 1;
        emitted = true;
        continue;
      }
      const header = /^([imsUuRx-]+)([):])/.exec(pattern.slice(index + 2));
      if (header) {
        const desired = applyFlagSpec(flags, header[1]);
        if (!desired) return null;
        const terminator = header[2];
        const nextIndex = index + 2 + header[0].length;
        if (terminator === ')') {
          if (sameFlags(flags, desired)) {
            // 无效果的内联标志，直接移除。
          } else if (groupDepth === 0 && !emitted) {
            // 仅允许位于表达式最前端的全局标志合并到 JS flags。
            for (const flag of ADJUSTABLE_FLAGS) {
              if (desired.has(flag)) flags.add(flag);
              else flags.delete(flag);
            }
          } else {
            return null;
          }
          index = nextIndex;
          continue;
        }
        // 作用域标志：仅当与当前标志一致时可退化为普通非捕获组。
        if (!sameFlags(flags, desired)) return null;
        source += '(?:';
        index = nextIndex;
        groupDepth += 1;
        emitted = true;
        continue;
      }
    }
    if (ch === '(') {
      groupDepth += 1;
      emitted = true;
    } else if (ch === ')') {
      if (groupDepth > 0) groupDepth -= 1;
      emitted = true;
    } else {
      emitted = true;
    }
    source += ch;
    index += 1;
  }

  return { source, flags: composeFlags(flags) };
}

/** 后端 Rust 合法但 JS 无法等价表示（由校验层宽松放行，本地高亮按无匹配降级）。 */
const RUST_ONLY_FLAG_SYNTAX =
  /\(\?(?:[imsUuRx-]*[UuRx][imsUuRx-]*[):]|[imsUuRx-]*-[imsUuRx-]+[):]|[imsUuRx-]+:)/;

export function isRustOnlyFlagSyntax(pattern: string): boolean {
  return RUST_ONLY_FLAG_SYNTAX.test(pattern);
}
