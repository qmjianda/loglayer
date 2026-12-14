"""搜索匹配计算（与过滤管线解耦的纯函数）。"""

import array
import subprocess
from typing import Optional

from loglayer.encoding import rg_encoding_for
from loglayer.rg_command import build_command

from .rg_process import RgProcess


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
    encoding: str = "utf-8",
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

    # 统一构造：开关在前、模式经 -e 显式传入、目标经 -- 分隔，
    # 字面查询以 - 开头也不会被 rg 当成选项。
    cmd = build_command(
        rg_path,
        search_config["query"],
        regex=bool(search_config.get("regex")),
        case_sensitive=bool(search_config.get("caseSensitive")),
        whole_word=bool(search_config.get("wholeWord")),
        line_number=True,
        target="-" if bounded_input is not None else file_path,
        encoding=rg_encoding_for(encoding),
    )

    matching_physicals = array.array("I")
    with RgProcess(
        cmd,
        bounded_input=bounded_input,
        stderr=subprocess.DEVNULL if bounded_input is not None else subprocess.PIPE,
        text=False,
    ) as rg:
        if rg.stdout:
            for match_line_bytes in rg.stdout:
                if is_cancelled and is_cancelled():
                    break
                match_line = match_line_bytes.decode("utf-8", errors="replace")
                parts = match_line.split(":", 1)
                if parts[0].isdigit():
                    # rg --line-number 输出天然按行号升序且每行至多一次，
                    # 直接 append 到 array('I')（4B/元素），避免 set() 的高内存开销
                    matching_physicals.append(int(parts[0]) - 1 + line_base)
        cancelled = bool(is_cancelled and is_cancelled())
        rg.finish(cancelled=cancelled, check=not cancelled, context="Search")

    return matching_physicals
