import json
import bisect

# 书签在工作区统一存储中的 KV 键前缀（按文件路径分键）
BOOKMARK_KV_PREFIX = "bookmarks."


class SearchPipeline:
    """
    Pipeline for search operations.
    Expected to be mixed into a class with:
    - self._sessions
    - self.pipelineFinished (Signal)
    """

    def get_search_match_index(self, file_id: str, rank: int) -> int:
        """rank → 可见行视觉索引。

        `search_matches` 存物理行号，返回前换算为视觉索引（无过滤时二者相等），
        保持对前端滚动语义的兼容。
        """
        if file_id not in self._sessions:
            return -1
        session = self._sessions[file_id]
        if session.search_matches is None or len(session.search_matches) == 0:
            return -1
        if rank < 0 or rank >= len(session.search_matches):
            return -1
        physical = session.search_matches[rank]
        return self.physical_to_visual_index(file_id, physical)

    def get_nearest_search_rank(
        self, file_id: str, current_index: int, direction: str
    ) -> int:
        """基于当前可见行索引，返回最近搜索匹配的 rank。

        `current_index` 为可见行视觉索引，先换算为物理行号再对
        `search_matches`（物理行号，有序）做 bisect。
        """
        if file_id not in self._sessions:
            return -1
        session = self._sessions[file_id]
        matches = session.search_matches
        if matches is None or len(matches) == 0:
            return -1

        if (
            session.visible_indices is not None
            and 0 <= current_index < len(session.visible_indices)
        ):
            current_physical = session.visible_indices[current_index]
        else:
            current_physical = current_index

        rank = bisect.bisect_right(matches, current_physical)

        if direction == "next":
            if rank < len(matches):
                return rank
            else:
                return 0  # Loop to start
        else:  # prev
            target_rank = rank - 1
            if target_rank >= 0:
                if matches[target_rank] == current_physical:
                    target_rank -= 1

                if target_rank >= 0:
                    return target_rank
                else:
                    return len(matches) - 1
            else:
                return len(matches) - 1

    def get_search_matches_range(
        self, file_id: str, start_rank: int, count: int
    ) -> str:
        """批量拉取 rank 区间内的匹配物理行号（JSON 数组）。"""
        if file_id not in self._sessions:
            return "[]"
        session = self._sessions[file_id]
        if session.search_matches is None:
            return "[]"
        start = max(0, start_rank)
        end = min(len(session.search_matches), start + count)
        if start >= end:
            return "[]"
        return json.dumps(session.search_matches[start:end].tolist())

    def physical_to_visual_index(self, file_id: str, physical_index: int) -> int:
        """Convert physical line index to virtual index (considering filtered visible lines)"""
        if file_id not in self._sessions:
            return physical_index

        session = self._sessions[file_id]

        if session.visible_indices is None:
            return physical_index

        visual_idx = bisect.bisect_left(session.visible_indices, physical_index)

        if (
            visual_idx < len(session.visible_indices)
            and session.visible_indices[visual_idx] == physical_index
        ):
            return visual_idx

        if visual_idx > 0:
            return visual_idx - 1
        return 0


class BookmarkPipeline:
    """
    Pipeline for bookmark operations.
    Expected to be mixed into a class with:
    - self._sessions
    - self._registry
    - self._emit_refresh_signal (method)
    """

    def _get_bookmark_layer(self, session):
        for layer in session.rendering_instances:
            if layer.__class__.__name__ == "BookmarkLayer":
                return layer
        return None

    def _ensure_bookmark_layer(self, session, file_id: str):
        layer = self._get_bookmark_layer(session)
        if layer is None:
            layer = self._registry.create_layer_instance(
                "BOOKMARK", {"color": "#f59e0b", "bookmarks": {}}
            )
            if layer:
                layer.id = f"system-bookmark-{file_id}"
                session.rendering_instances.append(layer)
                session.layers.append(
                    {
                        "id": layer.id,
                        "type": "BOOKMARK",
                        "name": "书签",
                        "enabled": True,
                        "isSystemManaged": True,
                        "config": {"color": "#f59e0b", "bookmarks": {}},
                    }
                )
        return layer

    def _sync_bookmark_config_and_refresh(self, session, layer, file_id):
        for l_conf in session.layers:
            if l_conf.get("id") == layer.id:
                l_conf["config"]["bookmarks"] = layer.bookmarks
                break

        session.rendering_cache.clear()
        self._emit_refresh_signal(file_id)

    def _session_and_store(self, file_id: str):
        """返回 (session, workspace_store)；文件未打开或无工作区时返回 (None, None)。"""
        session = self._sessions.get(file_id)
        if session is None or not getattr(session, "path", None):
            return None, None
        store = self._get_workspace_store()
        if store is None:
            return None, None
        return session, store

    def _persist_bookmarks(self, file_id: str) -> None:
        """将当前文件的书签写入工作区统一存储 `kv['bookmarks.<stored_path>']`。

        书签按文件历史存储路径分键（工作区内为相对根路径，与 files 表一致），
        随工作区持久化；跨平台或工作区移动后重开仍可恢复。
        """
        try:
            with self._workspace_lock:
                session, store = self._session_and_store(file_id)
                if session is None:
                    return
                layer = self._get_bookmark_layer(session)
                bookmarks = layer.bookmarks if layer else {}
                key = f"{BOOKMARK_KV_PREFIX}{self._to_stored_path(str(store.root), session.source_path)}"
                store.put(key, json.dumps(bookmarks))
        except Exception as e:
            print(f"[Bookmark] Persist error for {file_id}: {e}")

    def restore_bookmarks(self, file_id: str) -> None:
        """打开文件时从统一存储恢复书签到 BookmarkLayer（无则忽略）。"""
        try:
            with self._workspace_lock:
                session, store = self._session_and_store(file_id)
                if session is None:
                    return
                key = f"{BOOKMARK_KV_PREFIX}{self._to_stored_path(str(store.root), session.source_path)}"
                raw = store.get(key)
                if not raw:
                    return
                bookmarks = json.loads(raw)
                if not bookmarks or not isinstance(bookmarks, dict):
                    return
                layer = self._ensure_bookmark_layer(session, file_id)
                if layer is None:
                    return
                layer.bookmarks = {int(k): v for k, v in bookmarks.items()}
                # 同步到 session.layers 配置，供渲染与 sync_decorations 重建
                for l_conf in session.layers:
                    if l_conf.get("id") == layer.id:
                        l_conf["config"]["bookmarks"] = layer.bookmarks
                        break
        except Exception as e:
            print(f"[Bookmark] Restore error for {file_id}: {e}")

    @staticmethod
    def _valid_bookmark_index(session, line_index) -> bool:
        if (
            not isinstance(line_index, int)
            or isinstance(line_index, bool)
            or line_index < 0
        ):
            return False
        # 索引尚未完成（line_offsets 为空）时无法判断上界，只校验非负。
        line_count = len(session.line_offsets)
        return line_count == 0 or line_index < line_count

    @staticmethod
    def _visible_bookmarks(session, layer) -> dict:
        if layer is None:
            return {}
        line_count = len(session.line_offsets)
        return {
            k: v
            for k, v in layer.bookmarks.items()
            if k >= 0 and (line_count == 0 or k < line_count)
        }

    def toggle_bookmark(self, file_id: str, line_index: int) -> str:
        if file_id not in self._sessions:
            return "{}"
        session = self._sessions[file_id]
        if not self._valid_bookmark_index(session, line_index):
            layer = self._get_bookmark_layer(session)
            return json.dumps(self._visible_bookmarks(session, layer))
        layer = self._ensure_bookmark_layer(session, file_id)
        if not layer:
            return "{}"

        layer.toggle(line_index)
        self._sync_bookmark_config_and_refresh(session, layer, file_id)
        self._persist_bookmarks(file_id)
        return json.dumps(self._visible_bookmarks(session, layer))

    def get_bookmarks(self, file_id: str) -> str:
        if file_id not in self._sessions:
            return "{}"
        session = self._sessions[file_id]
        layer = self._get_bookmark_layer(session)
        return json.dumps(self._visible_bookmarks(session, layer))

    def update_bookmark_comment(
        self, file_id: str, line_index: int, comment: str
    ) -> str:
        if file_id not in self._sessions:
            return "{}"
        session = self._sessions[file_id]
        layer = self._get_bookmark_layer(session)
        if layer and self._valid_bookmark_index(session, line_index):
            layer.set_comment(line_index, comment)
            self._sync_bookmark_config_and_refresh(session, layer, file_id)
            self._persist_bookmarks(file_id)
        return json.dumps(self._visible_bookmarks(session, layer))

    def get_nearest_bookmark_index(
        self, file_id: str, current_index: int, direction: str
    ) -> int:
        if file_id not in self._sessions:
            return -1
        session = self._sessions[file_id]
        layer = self._get_bookmark_layer(session)
        if not layer:
            return -1

        return layer.get_nearest_index(
            current_index,
            direction,
            session.visible_indices,
            lambda pi: self.physical_to_visual_index(file_id, pi),
            line_count=len(session.line_offsets) or None,
        )

    def clear_bookmarks(self, file_id: str) -> str:
        if file_id not in self._sessions:
            return "{}"
        session = self._sessions[file_id]
        layer = self._get_bookmark_layer(session)
        if layer:
            layer.clear_all()
            self._sync_bookmark_config_and_refresh(session, layer, file_id)
            self._persist_bookmarks(file_id)
        return "{}"


# Backward compatibility alias
SearchMixin = SearchPipeline
