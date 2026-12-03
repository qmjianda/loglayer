"""搜索匹配计算（与过滤管线解耦的纯函数）。"""

import array
import subprocess
from typing import Optional

from .utils import get_creationflags


def intersect_sorted_indices(base, matches):
    """两个升序行号数组求交（O(n+m) 双指针，保持升序）。

    `base` 为 None 时表示"无图层过滤 = 全部行可见"，直接返回 `matches`；
    调用方只读结果，不应原地修改返回数组。
    """
    if base is None:
        return matches

    result = array.array("I")
    i = 0
    j = 0
    base_len = len(base)
    matches_len = len(matches)
    while i < base_len and j < matches_len:
        left = base[i]
        right = matches[j]
        if left == right:
            result.append(left)
            i += 1
            j += 1
        elif left < right:
            i += 1
        else:
            j += 1
    return result


def compute_search_matches(
    rg_path: str,
    file_path: str,
    search_config: Optional[dict],
    is_cancelled=None,
    bounded_input=None,
    line_base: int = 0,
) -> "array.array":
    """独立计算搜索匹配的物理行号，与过滤管线完全解耦。

    返回有序的匹配物理行号数组（`array.array('I')`）。搜索词为空或
    配置缺失时返回空数组。`is_cancelled` 为可选可调用对象，用于支持
    管线取消（循环中检查，返回 True 时提前终止）。
    """
    if not search_config or not search_config.get("query"):
        return array.array("I")
    if not rg_path:
        print("[Search] rg unavailable, returning empty matches")
        return array.array("I")

    cmd = [
        rg_path,
        "--line-number",
        "--no-heading",
        "--no-filename",
        "--color",
        "never",
    ]
    # 先追加所有开关，再追加 pattern：-e/--regexp 的下一项就是 pattern，
    # 若中间插入 -i/-w，rg 会把选项当作 pattern，导致搜索静默失效。
    pattern_flag = "-e" if search_config.get("regex") else "-F"
    if not search_config.get("caseSensitive"):
        cmd.append("-i")
    if search_config.get("wholeWord"):
        cmd.append("-w")
    cmd.extend([pattern_flag, search_config["query"]])
    cmd.append("-" if bounded_input is not None else file_path)

    matching_physicals = array.array("I")
    sp = None
    try:
        start = bounded_input.start if bounded_input is not None else subprocess.Popen
        sp = start(
            cmd,
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL if bounded_input is not None else subprocess.PIPE,
            text=False,
            creationflags=get_creationflags(),
        )
        if sp.stdout:
            for match_line_bytes in sp.stdout:
                if is_cancelled and is_cancelled():
                    break
                match_line = match_line_bytes.decode("utf-8", errors="replace")
                parts = match_line.split(":", 1)
                if parts[0].isdigit():
                    # rg --line-number 输出天然按行号升序且每行至多一次，
                    # 直接 append 到 array('I')（4B/元素），避免 set() 的高内存开销
                    matching_physicals.append(int(parts[0]) - 1 + line_base)
        if is_cancelled and is_cancelled():
            try:
                sp.terminate()
            except Exception:
                pass
        sp.wait(timeout=5)
        if bounded_input is not None:
            bounded_input.finish()
        returncode = getattr(sp, "returncode", 0)
        if is_cancelled and is_cancelled():
            return matching_physicals
        if returncode not in (0, 1):
            stderr = b""
            try:
                if getattr(sp, "stderr", None) is not None:
                    stderr = sp.stderr.read() or b""
            except Exception:
                pass
            detail = stderr.decode("utf-8", errors="replace").strip()
            raise OSError(
                f"Search failed (ripgrep exit {returncode})"
                + (f": {detail}" if detail else "")
            )
    except Exception:
        raise
    finally:
        # 取消/异常路径兜底：确保 rg 子进程被回收，不残留孤儿进程
        if sp is not None and sp.poll() is None:
            try:
                sp.terminate()
            except Exception:
                pass
            try:
                sp.wait(timeout=2)
            except Exception:
                try:
                    sp.kill()
                except Exception:
                    pass
        if bounded_input is not None:
            bounded_input.finish()

    return matching_physicals
