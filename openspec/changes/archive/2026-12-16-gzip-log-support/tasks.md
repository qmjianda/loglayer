# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `tests/unit/test_compressed.py`：验证 `is_gzip_path`、解压内容与缓存位置、同源复用同一缓存、源变化生成新缓存并清理旧缓存、损坏 gzip 报错、目录递归列表收录 `.gz`。
- [x] 1.2 新增 `tests/integration/test_gzip_log_support.py`：打开 `.gz` 后 `fileLoaded` 原始路径/名称/行数/解压大小、读取行内容、GBK 解码、JSON Lines 元数据、搜索、级别统计、书签跨重开恢复。
- [x] 1.3 集成测试覆盖压缩会话 `check_file_watch` 返回 `unavailable` 且不建监视任务、损坏 `.gz` 打开返回 false 且无会话、普通文件监视保持可用。
- [x] 1.4 运行 `python3 -m pytest tests/unit/test_compressed.py tests/integration/test_gzip_log_support.py -q` 确认失败（红）。

## 2. 解压缓存与后端集成

- [x] 2.1 新增 `backend/loglayer/compressed.py`：实现 gzip 识别、快照键缓存、流式原子解压、旧缓存清理与临时目录回退。
- [x] 2.2 `LogSession` 增加 `source_path`/`compressed`；`FileBridge.open_file` 打开 `.gz` 时解压并以解压路径建立会话，失败返回 false 不留会话。
- [x] 2.3 展示/持久化改用 `session.source_path`：`fileLoaded`（缓存命中/空文件/索引完成/编码切换）、`file_info`、导出器名称、书签 KV 键与失效键；内部缓存/管线保持解压读取路径。
- [x] 2.4 `check_file_watch` 对压缩会话返回 `state: "unavailable"` 且不创建监视任务；`get_log_files_recursive` 收录 `.gz`。
- [x] 2.5 运行新增测试与后端相关测试确认变绿。

## 3. 前端发现与文档

- [x] 3.1 前端 `useFileManagement.ts` 文件夹上传过滤与 `App.tsx` 文件输入 accept 接受 `.gz`。
- [x] 3.2 更新 `README.md` 中英说明 `.gz` 只读支持、解压缓存位置与不支持实时监视的限制。
- [x] 3.3 运行 `npm test`、`npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build` 全部通过。

## 4. 全量验证与收尾

- [x] 4.1 运行 `python3 -m pytest -q`、`ruff check backend tests` 全部通过。
- [x] 4.2 运行 `openspec-cn validate gzip-log-support --strict`。

## Workflow follow-up

- 在最终验证通过后归档该变更并同步主规范。
