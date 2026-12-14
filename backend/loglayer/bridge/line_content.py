"""统一的行内容读取：物理/可见行、有界解码、LOGIC Transform、渲染缓存。"""

from __future__ import annotations

from typing import Iterator, Optional

from loglayer.core import LayerStage, ProcessedLine
from loglayer.encoding import decode_bytes

from .session import LogSession

DEFAULT_MAX_BYTES = 10_000


class LineContentView:
    """在单个 session 上读取行内容。

    调用方负责会话查找、`read_lock` 与 watch 版本校验；本类只做
    offset → 有界解码 → LOGIC/Transform → 可选渲染缓存。
    """

    def __init__(self, session: LogSession):
        self.session = session

    def read_physical(
        self,
        physical_idx: int,
        *,
        max_bytes: int = DEFAULT_MAX_BYTES,
        strip_newlines: bool = False,
        mark_truncated: bool = True,
        strip: bool = False,
    ) -> Optional[str]:
        session = self.session
        offsets = session.line_offsets
        if physical_idx < 0 or physical_idx >= len(offsets):
            return None

        start_off = offsets[physical_idx]
        end_off = (
            offsets[physical_idx + 1]
            if physical_idx + 1 < len(offsets)
            else session.size
        )
        limit = max_bytes + 1 if mark_truncated else max_bytes
        chunk = session.read_bytes(start_off, end_off, limit)
        if mark_truncated and len(chunk) > max_bytes:
            chunk = chunk[:max_bytes] + b"... [truncated]"

        content = decode_bytes(chunk, session.encoding, "replace").replace("\r", "")
        if strip_newlines:
            content = content.replace("\n", "").strip()
        else:
            content = content.replace("\n", " ")
        if strip:
            content = content.strip()
        return self._apply_transforms(content)

    def read_visible(
        self, visual_idx: int, *, max_bytes: int = DEFAULT_MAX_BYTES
    ) -> Optional[dict]:
        if visual_idx < 0:
            return None

        session = self.session
        cached = session.rendering_cache.get(visual_idx)
        if cached is not None:
            return cached

        visible = session.visible_indices
        total = len(visible) if visible is not None else len(session.line_offsets)
        if visual_idx >= total:
            return None

        physical_idx = int(visible[visual_idx]) if visible is not None else visual_idx
        content = self.read_physical(physical_idx, max_bytes=max_bytes)
        if content is None:
            return None

        line_data = {"index": physical_idx, "content": content}
        # LRU Cache 会自动处理容量限制
        session.rendering_cache[visual_idx] = line_data
        return line_data

    def iter_visible(
        self, max_lines: int
    ) -> Iterator[tuple[int, Optional[int], str]]:
        """按当前可见顺序产出 (physical_idx, visual_idx, content)。

        导出使用，不写 rendering_cache，避免把全量导出行塞进 5000 条 LRU。
        """
        session = self.session
        visible = session.visible_indices
        if visible is None:
            total = min(len(session.line_offsets), max_lines)
            for physical_idx in range(total):
                content = self.read_physical(physical_idx, strip=True)
                if content is not None:
                    yield physical_idx, None, content
            return

        total = min(len(visible), max_lines)
        for visual_idx in range(total):
            physical_idx = int(visible[visual_idx])
            content = self.read_physical(physical_idx, strip=True)
            if content is not None:
                yield physical_idx, visual_idx, content

    def _apply_transforms(self, content: str) -> str:
        for layer in self.session.layer_instances:
            if layer.stage != LayerStage.LOGIC:
                continue
            result = layer.process_line(content)
            content = result.content if isinstance(result, ProcessedLine) else result
        return content
