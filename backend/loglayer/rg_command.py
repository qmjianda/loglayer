"""统一的 ripgrep 命令构造与退出码处理。

所有 rg 调用都经过这里，保证：
- 选项永远位于模式之前；
- 模式通过 `-e <pattern>` 显式传入，字面查询以 `-` 开头也不会被当成选项；
- 目标路径通过 `--` 与选项分隔；
- 退出码 0/1 视为正常（1 = 无匹配），其他退出码统一抛出可读错误。
"""

from collections.abc import Sequence

MAX_ERROR_DETAIL = 2000


class RipgrepError(OSError):
    """ripgrep 以非 0/1 退出码结束。"""


def pattern_args(
    query: str,
    *,
    regex: bool = False,
    case_sensitive: bool = False,
    whole_word: bool = False,
    invert: bool = False,
) -> list[str]:
    """返回匹配模式参数，所有开关都在 `-e <pattern>` 之前。"""
    args: list[str] = []
    if invert:
        args.append("-v")
    if not regex:
        args.append("-F")
    if not case_sensitive:
        args.append("-i")
    if whole_word:
        args.append("-w")
    args.extend(["-e", query])
    return args


def base_args(
    *,
    line_number: bool = False,
    only_matching: bool = False,
    json_output: bool = False,
    encoding: str | None = None,
) -> list[str]:
    """返回输出格式参数；JSON 模式由 rg 自带结构化字段。"""
    if json_output:
        return ["--json"]
    args = ["--no-heading", "--no-filename", "--color", "never"]
    if line_number:
        args.append("--line-number")
    if only_matching:
        args.append("--only-matching")
    if encoding:
        args.extend(["--encoding", encoding])
    return args


def build_command(
    rg_path: str,
    query: str,
    *,
    regex: bool = False,
    case_sensitive: bool = False,
    whole_word: bool = False,
    invert: bool = False,
    target: str | None = None,
    line_number: bool = False,
    only_matching: bool = False,
    json_output: bool = False,
    no_ignore_vcs: bool = False,
    exclude_globs: Sequence[str] | None = None,
    encoding: str | None = None,
) -> list[str]:
    """构造完整的 rg 命令（不经过 shell）。

    no_ignore_vcs：忽略 .gitignore（仍尊重 .ignore），用于工作区搜索日志——
    日志文件常被 .gitignore 排除，默认行为会导致搜索静默漏文件。
    exclude_globs：额外排除的 glob（如 node_modules/dist），避免搜索噪音目录。
    """
    cmd = [rg_path]
    cmd.extend(
        base_args(
            line_number=line_number,
            only_matching=only_matching,
            json_output=json_output,
            encoding=encoding,
        )
    )
    if no_ignore_vcs:
        cmd.append("--no-ignore-vcs")
    for pattern in exclude_globs or ():
        cmd.extend(["--glob", f"!{pattern}"])
    cmd.extend(
        pattern_args(
            query,
            regex=regex,
            case_sensitive=case_sensitive,
            whole_word=whole_word,
            invert=invert,
        )
    )
    if target is not None:
        cmd.extend(["--", target])
    return cmd


def raise_for_returncode(
    returncode: int,
    stderr: bytes | str = b"",
    context: str = "ripgrep",
) -> None:
    """退出码 0/1 正常；其他情况抛出带 stderr 摘要的 RipgrepError。"""
    if returncode in (0, 1):
        return
    if isinstance(stderr, bytes):
        detail = stderr.decode("utf-8", errors="replace").strip()
    else:
        detail = str(stderr).strip()
    if len(detail) > MAX_ERROR_DETAIL:
        detail = detail[:MAX_ERROR_DETAIL] + "…"
    message = f"{context} failed (ripgrep exit {returncode})"
    if detail:
        message += f": {detail}"
    raise RipgrepError(message)
