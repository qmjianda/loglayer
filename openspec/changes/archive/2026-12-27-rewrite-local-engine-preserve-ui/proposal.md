# Proposal: 本地引擎与状态内核重写（保留现有 UI 交互）

## Why

当前版本的性能上限受制于 Python 后端、`ripgrep` 子进程与全量行偏移/多级派生缓存（1.3GB、22.9M 行 fixture 上索引约 2.7s，首次时间范围过滤约 28.4s，取行链路还要经过 JSON 字符串的双向转码）；同时同一份逻辑状态分散在 `FileBridge`/`LogSession`/worker 线程、SQLite 缓存、前端 hooks/store/localStorage 中，导致迟到响应覆盖新状态、关闭/切换竞态、缓存失效不全、打开失败残留副作用等 BUG 反复出现（最近 200 个提交中 89 个为 `Fix:`）。

用户确认现有 UI 交互和功能继续保留，主要不满是性能与 BUG。因此本变更冻结产品行为，只重写 UI 下方的执行引擎和状态同步层。

## What Changes

- 以单一 Rust 原生日志内核替代 Python 行索引、逐行管线、`ripgrep` 子进程与 SQLite 派生缓存：稀疏块行目录、原生并行扫描/正则匹配、编码与压缩读取、统一条件查询与位图结果、可见行渲染段、取消/流式进度、内存预算，以及文件快照版本化与 watch 增量更新。
- 建立单写者、版本化的工作区状态内核：不可变 `SourceVersion`、两阶段命令（验证与准备 → 原子提交）、单调 revision/sequence、全局过期结果丢弃、重连快照恢复、服务端权威工作区文档；打开/搜索/时间/级别/JSON/书签/导出等操作统一走同一引擎与状态协议。
- 前后端协议改为单一类型化 RPC（Rust 类型生成 TS）；删除 JSON 字符串往返、手写请求 token，以及分散的临时缓存/保存哈希状态。前端保留现有 React 组件、布局、快捷键、视觉与交互，只替换状态接线。
- 强化性能与正确性验收：在 1.3GB fixture 上验证打开/索引、时间过滤、搜索、视口取行、watch 追加、内存与导出预算；既有编码、时间、JSON、图层、搜索语义必须与参考扫描结果一致；竞态类历史 BUG 转为确定性故障注入/回放验收。
- 为后续 `add-team-log-investigation-workflow` 预留不实现团队功能的扩展缝：不透明 `SourceId`、不可变 `SourceVersion`（支持 cutoff 视图）、`core`/`protocol`/`local` 分层、共享文档与 UI 私有状态分离、内容锚点书签、协议 revision/auth 上下文与可复现证据摘录。
- **BREAKING**（仅内部实现与内部协议）：移除 Python 后端、`ripgrep` 运行时依赖、SQLite 派生缓存与旧 REST/WS 协议；旧派生缓存可直接丢弃，工作区数据按新文档模型重建。用户可见的 UI 交互与功能不删除、不改变。
- 明确不做：不重写 UI 框架、不替换 DOM 虚拟滚动、不删除现有功能/插件入口、不实现团队模式/AI/CRDT/Postgres、不引入浏览器 Wasm 执行内核。

## Capabilities

### New Capabilities
- `native-log-engine`: 原生日志执行引擎的可观测性能、语义一致性、内存/取消/流式输出与版本化文件处理。
- `revisioned-workspace-state`: 单写者版本化工作区状态、命令原子提交、过期结果防护、重连恢复与类型化 RPC 契约。
- `ui-interaction-preservation`: 现有 UI 交互、快捷键、面板/布局与功能入口在重写期间保持不变，既有 UI 规格与端到端行为作为回归基线。
- `team-workflow-extension-seams`: 为实现团队调查工作流预留的源/版本/锚点/分层/协议/证据契约，不包含团队功能。

### Modified Capabilities
- `file-open-performance`: 用原生单次扫描达到级别统计与打开性能，不再依赖 `ripgrep` 子进程、元数据哈希缓存与旧 WebSocket 信号语义。
- `search-and-pipeline-cache`: 以版本化的内存结果复用替代 SQLite 冷缓存与文件哈希键；取消/替换语义保留。
- `index-metadata-cache`: 删除 SQLite 行偏移/过滤/搜索持久化缓存要求，由原生块目录与内存结果取代。
- `index-cache-consistency`: 删除 SQLite 快照写回与工作区缓存锁相关要求；源版本不可变与单写者状态在结构上保证一致性。
- `bridge-client-transport`: 将 REST/HTTP JSON 错误契约改为类型化 RPC 传输错误契约；前端单一客户端导入要求在重写后保留。
- `cache-lru-eviction`: 将磁盘/内存两级文件缓存淘汰要求调整为内存派生结果的字节预算 LRU 与缓存设置语义。
- `observability`: 诊断缓存的来源分类更新为内存结果命中/原生计算；调试视图与稳定并发快照要求保留。

## Impact

- 后端：整体替换 `backend/loglayer`（Python/FastAPI/workers/rg/cache/workspace SQLite）为 `loglayer-core`、`loglayer-protocol`、`loglayer-local` 等 Rust crate 组成的单二进制本地 host；Web 静态资源内嵌。
- 前端：保留 `frontend/src/components/**`、样式/主题、快捷键与交互；替换 `bridge_client.ts` 的 REST/WS/JSON-string 传输、`App.tsx` 及 hooks 中分散的状态/请求/缓存/保存同步编排，改为类型化 RPC 客户端 + 服务端快照投影；保留并扩展现有 Vitest/Playwright 回归。
- 数据与协议：移除 `.loglayer/cache.db` 派生缓存与旧实现协议；工作区状态由服务端单写者 workspace 文档承载，配置项映射到新引擎预算；保留 `.loglayer/` 目录位置与持久化要求。
- 测试与基准：1.3GB/22.9M 行 fixture、编码（UTF-8/UTF-16/GBK）、压缩、JSON Lines、watch 追加/截断/替换、故障注入/确定性回放、内存与延迟预算门禁；现有 E2E/组件测试作为 UI 行为基线。
- 依赖/构建：新增 Rust 工具链与原生依赖，删除 Python/ripgrep 运行时依赖；现有前端依赖保留（不换 UI 技术栈）。
