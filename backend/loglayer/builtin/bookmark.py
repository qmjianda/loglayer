import bisect
from loglayer.ui import ColorInput
from loglayer.core import RenderingLayer

class BookmarkLayer(RenderingLayer):
    """
    书签图层：在指定行号添加书签标记。
    书签信息存储在配置中，由前端管理添加/删除。
    """
    display_name = "书签图层"
    description = "为特定行添加书签标记"
    icon = "bookmark"
    is_system_managed = True  # 系统托管，不在图层列表显示
    
    inputs = [
        ColorInput("color", "书签颜色", value="#f59e0b"),
    ]
    
    def __init__(self, config=None):
        super().__init__(config)
        # bookmarks is now a dict: {line_index: comment_str}
        raw_bookmarks = config.get("bookmarks", []) if config else []
        self.bookmarks: dict[int, str] = {}
        if isinstance(raw_bookmarks, list):
            # Compatibility: convert old list format to dict
            for idx in raw_bookmarks:
                if self._valid_index(idx):
                    self.bookmarks[int(idx)] = ""
        elif isinstance(raw_bookmarks, dict):
            for key, value in raw_bookmarks.items():
                if isinstance(key, bool) or not isinstance(key, (int, str)):
                    continue
                if isinstance(key, str) and not key.strip().isdigit():
                    continue
                try:
                    idx = int(key)
                except (TypeError, ValueError):
                    continue
                if idx < 0:
                    continue
                self.bookmarks[idx] = value if isinstance(value, str) else ""

    @staticmethod
    def _valid_index(line_index) -> bool:
        return (
            isinstance(line_index, int)
            and not isinstance(line_index, bool)
            and line_index >= 0
        )

    def toggle(self, line_index: int):
        """切换特定行的书签状态；非法索引直接忽略。"""
        if not self._valid_index(line_index):
            return
        if line_index in self.bookmarks:
            del self.bookmarks[line_index]
        else:
            self.bookmarks[line_index] = ""

    def set_comment(self, line_index: int, comment: str):
        """设置书签注释；只更新已存在的合法书签。"""
        if not self._valid_index(line_index) or not isinstance(comment, str):
            return
        if line_index in self.bookmarks:
            self.bookmarks[line_index] = comment

    def clear_all(self):
        """清除所有书签"""
        self.bookmarks.clear()

    def get_nearest_index(self, current_index: int, direction: str, visual_indices: list, physical_to_visual_func, line_count: int | None = None) -> int:
        """获取最近的书签索引（处理虚拟/物理索引映射）。

        line_count 提供时只考虑小于该行数的书签，忽略历史/脏数据越界项。
        """
        sorted_bookmarks = [
            idx
            for idx in sorted(self.bookmarks)
            if idx >= 0 and (line_count is None or idx < line_count)
        ]
        if not sorted_bookmarks:
            return -1
        
        # 确定当前物理索引
        current_physical = current_index
        if visual_indices is not None:
            if len(visual_indices) == 0: return -1
            if 0 <= current_index < len(visual_indices):
                current_physical = visual_indices[current_index]
            elif current_index >= len(visual_indices):
                current_physical = visual_indices[-1] + 1
            else:
                current_physical = 0
        
        # 查找最近的物理索引
        if direction == 'next':
            idx = bisect.bisect_right(sorted_bookmarks, current_physical)
            target_physical = sorted_bookmarks[idx] if idx < len(sorted_bookmarks) else sorted_bookmarks[0]
        else:
            idx = bisect.bisect_left(sorted_bookmarks, current_physical) - 1
            target_physical = sorted_bookmarks[idx] if idx >= 0 else sorted_bookmarks[-1]
            
        return physical_to_visual_func(target_physical)
