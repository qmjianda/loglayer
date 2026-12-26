# Tasks

## 1. 规格与验收测试（红）

- [x] 1.1 完成 proposal/design/spec delta（workspace-persistence、loading-skeletons、log-viewer-rendering）
- [x] 1.2 新增后端失败验收测试：不可写工作区降级打开/安全默认值/不重复重试/切换恢复
- [x] 1.3 新增后端失败验收测试：索引中 sync 不提前 emit pipelineFinished/ready，完成后应用待处理配置
- [x] 1.4 新增前端失败验收测试：ruler 几何/指针映射纯函数、ruler 位于滚动条左侧且可拖动全量定位
- [x] 1.5 运行上述测试确认红灯（复现根因）

## 2. 实现

- [x] 2.1 `FileBridge` 缓存/工作区存储初始化降级与不可用标记（切换工作区重置）
- [x] 2.2 `LogSession.indexing/pending_pipeline` 与 `_start_pipeline`/`_on_indexing_finished`/`_emit_refresh_signal` 索引期隔离
- [x] 2.3 前端 `App` 索引期 `pipelineFinished` 守卫
- [x] 2.4 `useViewerGeometry` 测量 scrollbarWidth；`LogViewer` ruler 左移、pointer 拖动、滚轮转发
- [x] 2.5 纯函数 `computeRulerGeometry` / `rulerPointerYToScrollTop`

## 3. 验证与重构

- [x] 3.1 运行新增后端/前端测试转绿
- [x] 3.2 运行相关既有回归测试（sqlite 恢复、open_file 副作用、缓存工作区、viewerGeometry、LogViewer 相关）
- [x] 3.3 运行 `python3 -m pytest tests/unit`、`npx tsc --noEmit`、`npm run lint`、`npm test`、`npm run build`
- [x] 3.4 用 Playwright 对 30M 行日志验证：索引进度持续到 fileLoaded、ruler 拖动可到末尾且不遮原生滚动条
- [x] 3.5 运行 `ruff check backend tests` 与 `openspec-cn validate fix-readonly-workspace-large-file-open`
- [x] 3.6 按需简化重构并更新任务勾选


## 4. 重写分支适配（2026-12-27）

- [x] 4.1 将 Python `FileBridge` 降级语义落到 Rust `AppState::with_workspace`/RPC 写失败返回与 `Session::open` 无副作用校验；新增 host 单测覆盖不可写 `.loglayer` 打开与转换回退
- [x] 4.2 保持宿主单写者提交栅栏与前端 `indexingFileIdsRef` 守卫，确认索引期间无提前 `pipelineFinished`
- [x] 4.3 以自绘纵向滚动条 + 仅标记 Overview Ruler 替代原 Ruler 覆盖/拖动方案，补齐 44px 滑块/底部留白/独立列回归
- [x] 4.4 运行 `cargo test --workspace`、`npm test`、light/heavy E2E、`npm run build` 并归档变更
