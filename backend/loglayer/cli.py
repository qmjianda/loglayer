import os
import sys
import json
import asyncio
import hashlib
import socket
import threading
import time
import webbrowser
import urllib.request
import urllib.error
import uvicorn
import argparse

# Windows asyncio fix for [WinError 10054]
if sys.platform == "win32":
    try:
        asyncio.set_event_loop_policy(asyncio.WindowsSelectorEventLoopPolicy())
    except (AttributeError, OSError):
        # Fallback if event loop policy not available
        pass

from fastapi import FastAPI, WebSocket, WebSocketDisconnect, Request
from fastapi.responses import JSONResponse
from fastapi.staticfiles import StaticFiles
from fastapi.middleware.cors import CORSMiddleware
from pydantic import BaseModel, Field
from typing import Any, List
from contextlib import asynccontextmanager

from loglayer import __version__
from loglayer.access import AccessPolicy, url_with_token
from loglayer.bridge import FileBridge
from loglayer.paths import resolve_www_dir
from loglayer.text_validation import inspect_log_file
from loglayer.compressed import is_gzip_path

# Global bridge instance
bridge = FileBridge()

# Event loop reference for thread-safe broadcasting
main_loop = None

# 待前端就绪后应用的 CLI 路径（文件/文件夹），一次性消费。
_cli_paths_lock = threading.Lock()
_pending_cli_paths: list[str] = []


def cli_file_id(abs_path: str) -> str:
    """CLI 预加载文件的稳定 file_id（跨进程确定，避免路径去重失效）。

    用 md5 而非内置 hash()：后者受 PYTHONHASHSEED 影响、每次进程启动都不同，
    同一文件在不同后端进程会被视为不同 id，导致前端按路径去重失效。
    """
    st = os.stat(abs_path)
    digest = hashlib.md5(os.path.abspath(abs_path).encode("utf-8")).hexdigest()[:12]
    return f"cli-{int(st.st_mtime)}-{st.st_size}-{digest}"


def normalize_cli_paths(raw_paths: list[str]) -> list[str]:
    """将 CLI 传入路径按调用进程 cwd 归一化、去重，跳过不存在路径并提示。"""
    normalized: list[str] = []
    seen: set[str] = set()
    for raw in raw_paths or []:
        if not isinstance(raw, str) or not raw.strip():
            continue
        abs_path = os.path.abspath(os.path.expanduser(raw))
        key = os.path.normcase(abs_path)
        if key in seen:
            continue
        if not os.path.exists(abs_path):
            print(f"[CLI] Path not found: {raw}")
            continue
        seen.add(key)
        normalized.append(abs_path)
    return normalized


def queue_cli_paths(paths: list[str]) -> None:
    if not paths:
        return
    with _cli_paths_lock:
        _pending_cli_paths.extend(paths)


def _take_pending_cli_paths() -> list[str]:
    with _cli_paths_lock:
        paths = list(_pending_cli_paths)
        _pending_cli_paths.clear()
    return paths


def apply_cli_paths(paths: list[str]) -> list[dict]:
    """应用 CLI 路径：文件打开为会话，目录切换工作区并广播。"""
    policy = getattr(app.state, "access_policy", AccessPolicy.from_env())
    results: list[dict] = []
    for raw in paths or []:
        if not isinstance(raw, str) or not raw.strip():
            continue
        abs_path = os.path.abspath(os.path.expanduser(raw))
        if not policy.path_allowed(abs_path):
            print(f"[Access] Path is outside allowed roots: {abs_path}")
            results.append(
                {"path": abs_path, "ok": False, "error": "outside_allowed_roots"}
            )
            continue
        if os.path.isdir(abs_path):
            try:
                bridge.set_workspace_dir(abs_path)
                bridge.workspaceOpened.emit(abs_path)
                results.append({"path": abs_path, "kind": "folder", "ok": True})
            except Exception as e:
                print(f"[CLI] Failed to set workspace {abs_path}: {e}")
                results.append({"path": abs_path, "kind": "folder", "ok": False, "error": str(e)})
            continue
        if os.path.isfile(abs_path):
            try:
                # 工作区切换交给 open_file 在编码解析成功后执行，失败路径不留磁盘副作用
                opened = bridge.open_file_detailed(cli_file_id(abs_path), abs_path)
                ok = bool(opened.get("ok"))
                if not ok:
                    print(f"[CLI] Failed to open file: {abs_path} ({opened.get('code', 'open_failed')})")
                    results.append(
                        {
                            "path": abs_path,
                            "kind": "file",
                            "ok": False,
                            "error": opened.get("code", "open_failed"),
                            "status": opened.get("status"),
                            "inspection": opened.get("inspection"),
                        }
                    )
                else:
                    results.append({"path": abs_path, "kind": "file", "ok": True})
            except Exception as e:
                print(f"[CLI] Failed to open file {abs_path}: {e}")
                results.append({"path": abs_path, "kind": "file", "ok": False, "error": str(e)})
            continue
        print(f"[CLI] Path not found: {abs_path}")
        results.append({"path": abs_path, "ok": False, "error": "not_found"})
    return results


def forward_cli_paths(
    port: int,
    paths: list[str],
    token: str | None = None,
    host: str = "127.0.0.1",
    timeout: float = 10.0,
) -> dict:
    """向已运行的 LogLayer 实例转发 CLI 路径；失败时打印提示并返回错误结果。"""
    url = f"http://{host}:{port}/api/cli/open_paths"
    request = urllib.request.Request(
        url,
        data=json.dumps({"paths": list(paths)}).encode("utf-8"),
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    if token:
        request.add_header("Authorization", f"Bearer {token}")
    try:
        with urllib.request.urlopen(request, timeout=timeout) as response:
            return json.loads(response.read().decode("utf-8"))
    except urllib.error.HTTPError as e:
        if e.code == 401:
            print(
                "[CLI] Running LogLayer instance requires a token (HTTP 401); "
                "pass --token <token> or set LOGLAYER_TOKEN."
            )
        else:
            print(f"[CLI] Failed to forward paths to running instance (HTTP {e.code})")
        return {"ok": False, "error": f"http_{e.code}"}
    except Exception as e:
        print(f"[CLI] Failed to forward paths to running instance: {e}")
        return {"ok": False, "error": "connection_failed"}


@asynccontextmanager
async def lifespan(app: FastAPI):
    global main_loop
    main_loop = asyncio.get_running_loop()
    print("[Server] Event loop captured for signal broadcasting.")
    yield
    bridge.shutdown_conversions()
    print("[Server] Shutting down.")


# 1. Initialize FastAPI with lifespan
app = FastAPI(lifespan=lifespan)
app.state.access_policy = AccessPolicy.from_env()

# 令牌启用时仅 /api/version 保持公开（供 CLI 端口探测）
_PUBLIC_API_PATHS = {"/api/version"}
# 只读模式拒绝的显式写入类端点（内部索引/搜索缓存不在此列）
_READ_ONLY_BLOCKED = {
    ("POST", "/api/export_logs"),
    ("POST", "/api/convert_log_file"),
    ("POST", "/api/convert_invalid_log"),
    ("POST", "/api/convert_log_file/cancel"),
    ("POST", "/api/convert_invalid_log/cancel"),
    ("PUT", "/api/workspace/state"),
    ("PUT", "/api/workspace/files"),
    ("POST", "/api/workspace/files/remove"),
    ("POST", "/api/save_workspace_config"),
    ("POST", "/api/toggle_bookmark"),
    ("POST", "/api/clear_bookmarks"),
    ("POST", "/api/update_bookmark_comment"),
    ("POST", "/api/cache_config"),
    ("POST", "/api/cache/clear"),
}


def _require_allowed_path(path: str) -> None:
    """路径类 API 的白名单校验入口（未配置白名单时不限制）。"""
    app.state.access_policy.require_path(path)


@app.middleware("http")
async def access_control_middleware(request: Request, call_next):
    policy = app.state.access_policy
    path = request.url.path
    if path.startswith("/api/") and path not in _PUBLIC_API_PATHS:
        if policy.token:
            header = request.headers.get("authorization", "")
            scheme, _, credentials = header.partition(" ")
            if scheme.lower() != "bearer" or not policy.token_matches(credentials.strip()):
                return JSONResponse(
                    {"detail": "Unauthorized"},
                    status_code=401,
                    headers={"WWW-Authenticate": "Bearer"},
                )
        if policy.read_only and (request.method.upper(), path) in _READ_ONLY_BLOCKED:
            return JSONResponse({"detail": "Read-only mode"}, status_code=403)
    return await call_next(request)


# Enable CORS for development - restrict to localhost in production
# 注意：CORS 在访问控制中间件之后注册，Starlette 使其位于外层，401/403 响应仍带 CORS 头。
def get_cors_origins():
    import os

    env = os.environ.get("LOGLAYER_ENV", "development")
    if env == "production":
        return ["http://localhost:12345"]  # Production should be configured
    return [
        "http://localhost:3000",
        "http://127.0.0.1:3000",
        "http://localhost:12345",
        "http://127.0.0.1:12345",
    ]


app.add_middleware(
    CORSMiddleware,
    allow_origins=get_cors_origins(),
    allow_credentials=True,
    allow_methods=["*"],
    allow_headers=["*"],
)

# WebSocket Manager
class ConnectionManager:
    def __init__(self):
        self.active_connections: List[WebSocket] = []

    async def connect(self, websocket: WebSocket):
        await websocket.accept()
        self.active_connections.append(websocket)

    def disconnect(self, websocket: WebSocket):
        if websocket in self.active_connections:
            self.active_connections.remove(websocket)

    async def broadcast(self, message: dict):
        if not self.active_connections:
            return
        # Fire and forget broadcasting with robust delivery
        for connection in list(self.active_connections):
            try:
                await connection.send_json(message)
            except Exception as e:
                print(f"[WebSocket] Broadcast error to {connection}: {e}")
                self.disconnect(connection)


manager = ConnectionManager()


# Setup Bridge Signals to WebSocket
def broadcast_signal(signal_name, *args):
    """
    Called from backend threads/uvicorn threads to broadcast signals via WebSockets.
    """
    message = {"signal": signal_name, "args": args}

    if main_loop:
        try:
            # Schedule the coroutine on the main event loop from ANY thread
            asyncio.run_coroutine_threadsafe(manager.broadcast(message), main_loop)
        except Exception as e:
            print(f"[Bridge] Signal broadcast failed for {signal_name}: {e}")
    else:
        # Pre-broadcast or late broadcast
        print(f"[Bridge] Global loop not ready for signal: {signal_name}")


# Connect signals
bridge.fileLoaded.connect(lambda *args: broadcast_signal("fileLoaded", *args))
bridge.fileWatchUpdated.connect(lambda *args: broadcast_signal("fileWatchUpdated", *args))
bridge.pipelineFinished.connect(
    lambda *args: broadcast_signal("pipelineFinished", *args)
)
bridge.statsFinished.connect(lambda *args: broadcast_signal("statsFinished", *args))
bridge.operationStarted.connect(
    lambda *args: broadcast_signal("operationStarted", *args)
)
bridge.operationProgress.connect(
    lambda *args: broadcast_signal("operationProgress", *args)
)
bridge.operationError.connect(lambda *args: broadcast_signal("operationError", *args))
bridge.operationStatusChanged.connect(
    lambda *args: broadcast_signal("operationStatusChanged", *args)
)
bridge.pendingFilesCount.connect(
    lambda *args: broadcast_signal("pendingFilesCount", *args)
)
bridge.frontendReady.connect(lambda *args: broadcast_signal("frontendReady", *args))
bridge.workspaceOpened.connect(lambda *args: broadcast_signal("workspaceOpened", *args))


# ============================================================
# Request Models（类型化 JSON 请求体，FastAPI 自动校验 422 + 生成 OpenAPI schema）
# ============================================================


class OpenFileRequest(BaseModel):
    file_id: str
    file_path: str
    encoding: str | None = None


class CliOpenPathsRequest(BaseModel):
    paths: List[str] = Field(default_factory=list)


class SetFileEncodingRequest(BaseModel):
    file_id: str
    encoding: str = "auto"


class InspectTextFileRequest(BaseModel):
    file_path: str
    encoding: str | None = None


class ConvertLogFileRequest(BaseModel):
    file_path: str
    encoding: str | None = None
    policy_id: str | None = None
    snapshot: dict[str, Any] | None = None


class ConvertInvalidLogRequest(ConvertLogFileRequest):
    pass


class ConversionCancelRequest(BaseModel):
    operation_id: str


class SyncLayersRequest(BaseModel):
    file_id: str
    layers_json: str
    search_json: str | None = None


class SyncDecorationsRequest(BaseModel):
    file_id: str
    layers_json: str


class LinesByIndicesRequest(BaseModel):
    file_id: str
    indices: list[int]


class SearchRipgrepRequest(BaseModel):
    file_id: str
    query: str
    regex: bool = False
    case_sensitive: bool = False
    whole_word: bool = False
    mode: str = "highlight"


class SearchWorkspaceRequest(BaseModel):
    root: str = ""
    query: str = ""
    regex: bool = False
    case_sensitive: bool = False
    whole_word: bool = False
    max_results: int = 1000


class FileIdRequest(BaseModel):
    file_id: str


class ListDirectoryRequest(BaseModel):
    path: str = ""


class SaveWorkspaceConfigRequest(BaseModel):
    folder_path: str
    config_json: str


class PutWorkspaceStateRequest(BaseModel):
    folder_path: str | None = None
    key: str = ""
    value: str = ""


class PutWorkspaceFilesRequest(BaseModel):
    folder_path: str | None = None
    files: list[dict[str, Any]] = Field(default_factory=list)


class RemoveWorkspaceFileRequest(BaseModel):
    folder_path: str | None = None
    path: str = ""


class CacheConfigRequest(BaseModel):
    cache_size_mb: int = 2048


class WorkerConfigRequest(BaseModel):
    max_workers: int = 4


class ToggleBookmarkRequest(BaseModel):
    file_id: str
    line_index: int


class UpdateBookmarkCommentRequest(BaseModel):
    file_id: str
    line_index: int
    comment: str


class FileWatchRequest(BaseModel):
    file_id: str


class ExportLogsRequest(BaseModel):
    file_id: str
    output_path: str
    format: str = "txt"
    include_line_numbers: bool = True


class ExportVisibleContentRequest(BaseModel):
    file_id: str = ""
    format: str = "txt"
    include_line_numbers: bool = True


# 2. Define API Endpoints (FastAPI)
@app.websocket("/ws")
async def websocket_endpoint(websocket: WebSocket):
    policy = app.state.access_policy
    if policy.token and not policy.token_matches(websocket.query_params.get("token")):
        await websocket.close(code=1008)
        return
    await manager.connect(websocket)
    try:
        while True:
            # Ping/Pong or keep-alive if needed
            data = await websocket.receive_text()
    except WebSocketDisconnect:
        manager.disconnect(websocket)


@app.get("/api/platform")
def get_platform():
    return bridge.get_platform_info()


@app.get("/api/version")
def get_version():
    return {"version": __version__, "os": bridge.get_platform_info()}


@app.get("/api/has_native_dialogs")
def has_native_dialogs():
    """桌面壳已移除：前端统一使用远程路径选择器。"""
    return False


@app.post("/api/open_file")
def open_file(data: OpenFileRequest):
    _require_allowed_path(data.file_path)
    result = bridge.open_file_detailed(data.file_id, data.file_path, data.encoding)
    if result.get("ok"):
        return True
    # 保持旧接口兼容：不存在/非文件/无法解压/编码名无效仍返回 false。
    if result.get("status") in {"not_found", "error", "invalid_encoding", "invalid_compressed"}:
        return False
    return JSONResponse(result, status_code=422)


@app.post("/api/cli/open_paths")
def cli_open_paths(data: CliOpenPathsRequest):
    """接收 CLI 路径：前端已连接则立即应用，否则排队等待 /api/ready。"""
    paths = [p.strip() for p in data.paths if isinstance(p, str) and p.strip()]
    if not paths:
        return {"ok": True, "dispatched": False, "results": []}
    if manager.active_connections:
        results = apply_cli_paths(paths)
        return {"ok": all(item.get("ok") for item in results), "dispatched": True, "results": results}
    queue_cli_paths(paths)
    return {"ok": True, "dispatched": False, "results": []}


@app.get("/api/open_files")
def get_open_files():
    """当前后端会话的 file_id 列表，用于前端重连对账恢复。"""
    return {"file_ids": bridge.get_open_file_ids()}


@app.get("/api/encodings")
def get_encodings():
    from loglayer.encoding import list_encoding_options

    return list_encoding_options()


@app.post("/api/set_file_encoding")
def set_file_encoding(data: SetFileEncodingRequest):
    result = bridge.set_file_encoding_detailed(data.file_id, data.encoding)
    if result.get("ok"):
        return True
    if result.get("status") in {"not_found", "invalid_encoding", "error"}:
        return False
    return JSONResponse(result, status_code=422)


@app.post("/api/inspect_text_file")
def inspect_text_file(data: InspectTextFileRequest):
    """只读复查文本有效性；不改变任何会话、工作区或缓存状态。"""
    _require_allowed_path(data.file_path)
    try:
        return inspect_log_file(data.file_path, data.encoding)
    except ValueError as error:
        return JSONResponse(
            {"ok": False, "code": "invalid_encoding", "error": str(error)},
            status_code=422,
        )
    except OSError as error:
        return JSONResponse(
            {"ok": False, "code": "file_not_found", "error": str(error)},
            status_code=404,
        )


@app.post("/api/convert_log_file")
def convert_log_file(data: ConvertLogFileRequest):
    _require_allowed_path(data.file_path)
    return bridge.start_log_conversion(
        data.file_path, data.encoding, data.policy_id, data.snapshot
    )


@app.post("/api/convert_invalid_log")
def convert_invalid_log(data: ConvertInvalidLogRequest):
    _require_allowed_path(data.file_path)
    return bridge.start_log_conversion(
        data.file_path, data.encoding, data.policy_id, data.snapshot
    )


@app.get("/api/convert_log_file/{operation_id}")
def get_log_conversion(operation_id: str):
    operation = bridge.get_log_conversion(operation_id)
    if operation is None:
        return JSONResponse({"detail": "Conversion operation not found"}, status_code=404)
    return operation


@app.post("/api/convert_log_file/cancel")
def cancel_log_conversion(data: ConversionCancelRequest):
    operation = bridge.cancel_log_conversion(data.operation_id)
    if operation is None:
        return JSONResponse({"detail": "Conversion operation not found"}, status_code=404)
    return operation


@app.post("/api/convert_invalid_log/cancel")
def cancel_invalid_log_conversion(data: ConversionCancelRequest):
    return cancel_log_conversion(data)


@app.post("/api/sync_all")
def sync_all(data: SyncLayersRequest):
    return bridge.sync_all(data.file_id, data.layers_json, data.search_json)


@app.post("/api/sync_layers")
def sync_layers(data: SyncLayersRequest):
    return bridge.sync_layers(data.file_id, data.layers_json, data.search_json)


@app.post("/api/sync_decorations")
def sync_decorations(data: SyncDecorationsRequest):
    return bridge.sync_decorations(data.file_id, data.layers_json)


@app.get("/api/read_processed_lines")
def read_processed_lines(
    file_id: str, start_line: int, count: int,
    session_id: str | None = None, revision: int | None = None,
):
    # Returns raw string from backend, FastAPI will wrap it in JSON correctly
    return json.loads(bridge.read_processed_lines(
        file_id, start_line, count, session_id=session_id, revision=revision,
    ))


@app.post("/api/get_lines_by_indices")
def get_lines_by_indices(data: LinesByIndicesRequest):
    """获取指定索引的行内容"""
    return json.loads(bridge.get_lines_by_indices(data.file_id, data.indices))


@app.get("/api/get_search_match_index")
def get_search_match_index(file_id: str, rank: int):
    return bridge.get_search_match_index(file_id, rank)


@app.get("/api/get_nearest_search_rank")
def get_nearest_search_rank(file_id: str, current_index: int, direction: str):
    return bridge.get_nearest_search_rank(file_id, current_index, direction)


@app.get("/api/get_search_matches_range")
def get_search_matches_range(file_id: str, start_rank: int, count: int):
    return json.loads(bridge.get_search_matches_range(file_id, start_rank, count))


@app.get("/api/get_search_results_page")
def get_search_results_page(file_id: str, start_rank: int, count: int):
    return json.loads(bridge.get_search_results_page(file_id, start_rank, count))


@app.get("/api/get_layer_registry")
def get_layer_registry():
    return bridge._registry.get_all_types()


@app.get("/api/diagnostics")
def diagnostics():
    """诊断数据：缓存命中统计 + 各文件管线阶段耗时（可观测，3.4）。"""
    return json.loads(bridge.get_diagnostics())


@app.get("/api/get_ui_widgets")
def get_ui_widgets():
    """获取所有已加载插件定义的 UI 挂件信息"""
    return bridge._registry.get_ui_widgets()


@app.get("/api/get_widget_data")
def get_widget_data(type_id: str):
    """获取指定挂件的实时数据"""
    return bridge._registry.get_widget_data(type_id)


@app.post("/api/reload_plugins")
def reload_plugins():
    return bridge.reload_plugins()


@app.post("/api/ready")
def ready():
    bridge.ready()
    pending = _take_pending_cli_paths()
    if pending:
        apply_cli_paths(pending)
    return True


@app.post("/api/search_ripgrep")
def search_ripgrep(data: SearchRipgrepRequest):
    return bridge.search_ripgrep(
        data.file_id,
        data.query,
        data.regex,
        data.case_sensitive,
        data.whole_word,
        data.mode,
    )


@app.post("/api/search_workspace")
def search_workspace(data: SearchWorkspaceRequest):
    _require_allowed_path(data.root)
    return bridge.search_workspace(
        data.root,
        data.query,
        data.regex,
        data.case_sensitive,
        data.whole_word,
        data.max_results,
    )


@app.post("/api/close_file")
def close_file(data: FileIdRequest):
    bridge.close_file(data.file_id)
    return True


@app.get("/api/select_files")
def select_files():
    return json.loads(bridge.select_files())


@app.get("/api/select_folder")
def select_folder():
    return bridge.select_folder()


@app.get("/api/list_logs_in_folder")
def list_logs_in_folder(folder_path: str):
    _require_allowed_path(folder_path)
    return json.loads(bridge.list_logs_in_folder(folder_path))


@app.get("/api/list_directory")
def list_directory(folder_path: str):
    _require_allowed_path(folder_path)
    return json.loads(bridge.list_directory(folder_path))


@app.post("/api/list_directory")
def list_directory_post(data: ListDirectoryRequest):
    """POST 版本的目录列表 API，用于远程路径选择器"""
    folder_path = data.path
    _require_allowed_path(folder_path)
    items = json.loads(bridge.list_directory(folder_path))
    return {"items": items, "path": folder_path}


@app.post("/api/save_workspace_config")
def save_workspace_config(data: SaveWorkspaceConfigRequest):
    _require_allowed_path(data.folder_path)
    return bridge.save_workspace_config(data.folder_path, data.config_json)


@app.get("/api/load_workspace_config")
def load_workspace_config(folder_path: str):
    _require_allowed_path(folder_path)
    return bridge.load_workspace_config(folder_path)


# ============================================================
# 工作区统一存储 APIs（布局/书签/设置经 KV，文件历史经 files 表）
# ============================================================


@app.get("/api/workspace/state")
def get_workspace_state(key: str, folder_path: str = ""):
    """读取一个工作区 KV 状态（如 layout / bookmarks.<path>）。"""
    if folder_path:
        _require_allowed_path(folder_path)
    return bridge.get_workspace_state(key, folder_path)


@app.put("/api/workspace/state")
def put_workspace_state(data: PutWorkspaceStateRequest):
    """原子写一个工作区 KV 状态。"""
    folder_path = data.folder_path
    if folder_path:
        _require_allowed_path(folder_path)
    return bridge.set_workspace_state(folder_path, data.key, data.value)


@app.get("/api/workspace/files")
def get_workspace_files(folder_path: str = ""):
    """读取工作区文件历史列表。"""
    if folder_path:
        _require_allowed_path(folder_path)
    return bridge.get_workspace_files(folder_path)


@app.put("/api/workspace/files")
def put_workspace_files(data: PutWorkspaceFilesRequest):
    """事务写工作区文件历史。"""
    folder_path = data.folder_path
    if folder_path:
        _require_allowed_path(folder_path)
    return bridge.set_workspace_files(folder_path, data.files)


@app.post("/api/workspace/files/remove")
def remove_workspace_file(data: RemoveWorkspaceFileRequest):
    """从工作区文件历史中删除单条记录（幂等）。"""
    folder_path = data.folder_path
    if folder_path:
        _require_allowed_path(folder_path)
    return bridge.remove_workspace_file(folder_path, data.path)


# ============================================================
# SQLite 元数据缓存 APIs
# ============================================================


@app.get("/api/cache_config")
def get_cache_config():
    """获取缓存配置与占用情况。"""
    return bridge.get_cache_config()


@app.post("/api/cache_config")
def set_cache_config(data: CacheConfigRequest):
    """更新缓存大小（MB）。"""
    return bridge.set_cache_size_mb(data.cache_size_mb)


@app.post("/api/cache/clear")
def clear_cache():
    """清空缓存（当前编辑文件除外）。"""
    return bridge.clear_cache()


# ============================================================
# Worker Pool Configuration APIs
# ============================================================


@app.get("/api/worker_config")
def get_worker_config():
    """Get current worker pool configuration."""
    return bridge.get_worker_config()


@app.post("/api/worker_config")
def set_worker_config(data: WorkerConfigRequest):
    """Set worker pool size dynamically.

    Request body:
        max_workers: int (1-32)
    """
    return bridge.set_worker_count(data.max_workers)


# ============================================================
# Bookmark APIs
# ============================================================


@app.post("/api/toggle_bookmark")
def toggle_bookmark(data: ToggleBookmarkRequest):
    """切换指定行的书签状态"""
    return json.loads(bridge.toggle_bookmark(data.file_id, data.line_index))


@app.get("/api/get_bookmarks")
def get_bookmarks(file_id: str):
    """获取当前文件的书签列表"""
    return json.loads(bridge.get_bookmarks(file_id))


@app.get("/api/get_nearest_bookmark_index")
def get_nearest_bookmark_index(file_id: str, current_index: int, direction: str):
    """查找最近的书签索引"""
    return bridge.get_nearest_bookmark_index(file_id, current_index, direction)


@app.post("/api/clear_bookmarks")
def clear_bookmarks(data: FileIdRequest):
    """清除指定文件的所有书签"""
    return json.loads(bridge.clear_bookmarks(data.file_id))


@app.post("/api/update_bookmark_comment")
def update_bookmark_comment(data: UpdateBookmarkCommentRequest):
    """更新书签注释"""
    return json.loads(
        bridge.update_bookmark_comment(data.file_id, data.line_index, data.comment)
    )


@app.get("/api/physical_to_visual_index")
def physical_to_visual_index(file_id: str, physical_index: int):
    """将物理行索引转换为虚拟行索引"""
    return bridge.physical_to_visual_index(file_id, physical_index)


@app.get("/api/file_info")
def get_file_info(file_id: str):
    """获取文件信息（用于文件监视）"""
    session = bridge._sessions.get(file_id)
    if not session:
        return {"error": "File not found"}

    import os

    try:
        source_path = session.source_path
        stat = os.stat(source_path)
        return {
            "path": source_path,
            "size": stat.st_size,
            "mtime": stat.st_mtime,
            "lineCount": len(session.line_offsets),
            **bridge._file_metadata_fields(session),
        }
    except Exception as e:
        return {"error": str(e)}


@app.post("/api/check_file_watch")
def check_file_watch(data: FileWatchRequest):
    return bridge.check_file_watch(data.file_id)


@app.get("/api/log_level_stats")
def get_log_level_stats(file_id: str):
    """获取日志级别统计"""
    return json.loads(bridge.get_log_level_stats(file_id))


# ============================================================
# Export APIs
# ============================================================


@app.post("/api/export_logs")
def export_logs(data: ExportLogsRequest):
    """导出日志文件"""
    from loglayer.export import LogExporter

    _require_allowed_path(data.output_path)
    file_id = data.file_id
    output_path = data.output_path
    format = data.format
    include_line_numbers = data.include_line_numbers

    if file_id not in bridge._sessions:
        return {"success": False, "error": "File not found"}

    session = bridge._sessions[file_id]
    exporter = LogExporter(file_id, session.source_path)

    success = exporter.export_visible_lines(
        bridge, output_path, format, include_line_numbers
    )

    return {"success": success, "path": output_path if success else None}


@app.post("/api/export_visible_content")
def export_visible_content(data: ExportVisibleContentRequest):
    """渲染当前可见行并返回内容，供浏览器下载。"""
    return bridge.export_visible_content(
        data.file_id,
        data.format,
        data.include_line_numbers,
    )


# Serve Frontend（wheel 内 assets/www；源码模式回退仓库 dist/）
www_dir = resolve_www_dir()
if www_dir is not None:
    app.mount("/", StaticFiles(directory=str(www_dir), html=True), name="static")


def run_server(host, port):
    try:
        uvicorn.run(app, host=host, port=port, log_level="warning")
    except BaseException as e:
        print(f"[ServerThread] Error: {e}")


def _is_loglayer_running(port: int) -> bool:
    """探测端口上是否已有 LogLayer 实例（用 /api/version 避免误判其他服务）。"""
    try:
        with urllib.request.urlopen(
            f"http://127.0.0.1:{port}/api/version", timeout=0.6
        ) as response:
            payload = json.loads(response.read().decode("utf-8"))
            return "version" in payload
    except Exception:
        return False


def _port_in_use(port: int) -> bool:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as sock:
        sock.settimeout(0.3)
        return sock.connect_ex(("127.0.0.1", port)) == 0


def _pick_free_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


def _wait_ready(port: int, timeout: float = 10.0) -> bool:
    deadline = time.time() + timeout
    while time.time() < deadline:
        if _is_loglayer_running(port):
            return True
        time.sleep(0.1)
    return False


def _browser_url(host: str, port: int) -> str:
    if host in ("0.0.0.0", "127.0.0.1", "localhost"):
        return f"http://127.0.0.1:{port}"
    return f"http://{host}:{port}"


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description="LogLayer - Log file viewer")
    parser.add_argument("paths", nargs="*", help="Files or folders to open")
    parser.add_argument("--port", type=int, default=12345, help="Backend server port")
    parser.add_argument(
        "--host",
        type=str,
        default="127.0.0.1",
        help="Backend server host (use 0.0.0.0 for external access)",
    )
    parser.add_argument(
        "--no-browser",
        action="store_true",
        help="Do not open a browser window (server/Docker mode)",
    )
    parser.add_argument(
        "--token",
        type=str,
        default=None,
        help="Require Bearer token for API/WebSocket access (or LOGLAYER_TOKEN)",
    )
    parser.add_argument(
        "--read-only",
        action="store_true",
        help="Reject explicit write APIs (export to file, workspace/bookmarks writes, cache admin)",
    )
    parser.add_argument(
        "--allowed-root",
        action="append",
        default=[],
        metavar="DIR",
        help="Restrict filesystem APIs to this root directory (repeatable; or LOGLAYER_ALLOWED_ROOTS)",
    )
    parser.add_argument(
        "--version", action="version", version=f"LogLayer {__version__}"
    )
    return parser


def main():
    parser = build_parser()
    args = parser.parse_args()

    host = args.host
    port = args.port

    policy = AccessPolicy.resolve(
        host,
        token=args.token,
        read_only=args.read_only,
        allowed_roots=args.allowed_root,
    )
    app.state.access_policy = policy
    cli_paths = normalize_cli_paths(args.paths)

    if _port_in_use(port):
        if _is_loglayer_running(port):
            url = _browser_url(host, port)
            print(f"LogLayer is already running at {url}")
            if cli_paths:
                result = forward_cli_paths(port, cli_paths, token=policy.token)
                if result.get("dispatched"):
                    failed = [
                        item for item in result.get("results", []) if not item.get("ok")
                    ]
                    if failed:
                        descriptions = [
                            f"{item.get('path', '')} ({item.get('error', 'failed')})"
                            for item in failed
                        ]
                        print(
                            f"[CLI] Forwarded {len(cli_paths)} path(s); "
                            f"failed: {', '.join(descriptions)}"
                        )
                        sys.exit(1)
                    print(f"[CLI] Forwarded {len(cli_paths)} path(s) to running instance.")
                elif result.get("ok"):
                    print(
                        f"[CLI] Queued {len(cli_paths)} path(s) until the frontend is ready."
                    )
                else:
                    print("[CLI] Failed to forward paths to the running instance.")
                    sys.exit(1)
            access_url = url_with_token(url, policy.token)
            if not args.no_browser:
                webbrowser.open(access_url)
            return
        port = _pick_free_port()
        print(f"[Main] Port {args.port} is busy; using {port}")

    # 非交互式 CLI 打开：非法文件立即报告稳定错误码并以非零状态退出，不自动转换。
    for raw in cli_paths:
        abs_path = os.path.abspath(os.path.expanduser(raw))
        if not policy.path_allowed(abs_path) or not os.path.isfile(abs_path):
            continue
        if is_gzip_path(abs_path):
            continue
        try:
            inspection = inspect_log_file(abs_path, None)
        except Exception as error:
            print(f"[CLI] Failed to inspect log file {abs_path}: {error}")
            sys.exit(1)
        if inspection.get("status") != "valid":
            code = {
                "invalid_text": "invalid_text_file",
                "encoding_mismatch": "encoding_mismatch",
                "binary": "binary_file",
            }.get(inspection.get("status"), "invalid_log_file")
            print(f"[CLI] Invalid log file: {abs_path} ({code})")
            sys.exit(1)

    # 新实例：CLI 路径进入待处理队列，由前端 /api/ready 一次性消费，避免信号早于 WS 连接丢失。
    queue_cli_paths(cli_paths)

    server = threading.Thread(target=run_server, args=(host, port), daemon=True)
    server.start()

    if not _wait_ready(port):
        print(f"[Main] Server failed to start on {_browser_url(host, port)}")
        sys.exit(1)

    base_url = _browser_url(host, port)
    access_url = url_with_token(base_url, policy.token)
    if policy.generated_token:
        print(
            "[Access] Non-loopback host without --token; generated access token is embedded in the URL below."
        )
    if www_dir is None:
        print(f"Backend running on {base_url}")
        if policy.token:
            print(
                f"[Access] Token required; append ?token={policy.token} to the frontend URL"
            )
        print("Frontend not built; run `npm run dev` for http://localhost:3000")
    else:
        print(f"LogLayer running at {access_url}")
        if not args.no_browser and host in ("127.0.0.1", "localhost", "0.0.0.0"):
            webbrowser.open(access_url)

    try:
        while True:
            time.sleep(1)
    except KeyboardInterrupt:
        pass
    except BaseException as e:
        if not isinstance(e, KeyboardInterrupt):
            print(f"[Main] Error: {e}")
            import traceback

            traceback.print_exc()


if __name__ == "__main__":
    main()
