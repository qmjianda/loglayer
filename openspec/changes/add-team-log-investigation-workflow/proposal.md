# Proposal: 团队日志调查工作流

## Why

当前 LogLayer 是本地单人日志查看器，测试团队在日志服务器上复现 BUG 后，开发需要自行寻找日志目录、文件和时间范围；分析过程与结论散落在聊天或截图中，无法在禅道形成可追溯证据，也无法沉淀为团队方法或 AI 可用知识。

这个机会是把 LogLayer 扩展为面向测试/开发协作的团队日志调查工作流：测试用命令行生成“日志现场链接”贴到禅道，开发在原现场完成分析并发布可回帖的分析报告，验证过的调查过程再进入团队知识库与 AI 辅助/复盘闭环。所有能力部署在内网。

## What Changes

- 新增团队模式：测试服务器运行团队日志服务，按授权日志源创建只读日志分享；支持 CLI 生成可粘贴到禅道的链接，带文件截止点/manifest、有效期、撤销、脱敏、角色与审计。
- 新增调查工作区：开发从分享链接进入调查案例，恢复预打开文件/布局/搜索/图层/书签，保存草稿并发布不可变版本的分析报告，报告固化证据摘录、时间线、结论与建议，可回贴禅道。
- 新增日志标注与知识关联：支持跨文件的稳定锚点标注、双向链接、反向链接、评论与证据图/时间线，基于 W3C Web Annotation 风格的 body/target/motivation/selector 模型。
- 新增实时协作目标架构：领域对象采用服务端权威事件溯源；多人协同编辑调查笔记本正文采用 CRDT，并通过确定性多端同步测试验证，不因实现复杂度降级为临时方案。
- 新增共享日志引擎与性能隔离：共享文件会话/索引/搜索与图层缓存、singleflight、有界并行任务队列、配额与 cgroup 资源隔离；以 Rust 统一核心实现服务端、本地助手与浏览器 Wasm 的扫描/索引/解析语义，通过 PyO3 嵌入现有 Python 控制面。
- 新增浏览器渐进加速：Worker + Wasm SIMD 为基线，可选 Wasm threads/JSPI 流式，OPFS + DuckDB-Wasm/SQLite-Wasm 做结构化本地分析与缓存，可选 WebGPU 可视化渲染，重任务可下沉本地 Rust 助手；所有能力特性检测并回退。
- 新增 AI 调查助手与知识闭环：提供内网只读 MCP 工具服务、结构化调查记录 Schema、证据引用、权限感知的相似案例/排查方法检索、复盘草稿生成、评测集与受控数据集导出；日志/评论视为不可信输入，强制防 Prompt Injection 与审计。
- 新增“AI 作为主要开发者”的工程契约：单一事实源 schema/类型、跨原生/Wasm/Python 的共享测试向量、确定性回放/模拟、属性与模糊测试、自动性能基线、浏览器 headless 验收、模块级 AGENTS 文档与固定工具链。
- 本地单人模式保持兼容；团队模式作为新增运行模式，不破坏既有本地工作区与插件机制。

## Capabilities

### New Capabilities

- `team-log-sharing`: 团队服务的授权日志源、只读分享 manifest、CLI 链接生成、访问控制、有效期/撤销、脱敏与审计。
- `investigation-workspace`: 以 BUG/调查案例为中心的日志现场恢复、分析会话、草稿保存、不可变版本化报告发布与禅道回贴。
- `log-annotations`: 跨文件稳定锚点标注、链接/反向链接、评论、证据时间线与局部证据图、锚点漂移恢复。
- `realtime-collaboration`: 事件溯源领域模型与 CRDT 协同调查文档、presence、离线和确定性合并；权限由服务端强制。
- `shared-log-engine`: 多用户共享文件会话/缓存/singleflight/有界队列/配额隔离；Rust 核心在服务端、本地助手与 Wasm 间保持语义一致。
- `browser-log-acceleration`: 浏览器分层计算与回退策略（Worker、Wasm SIMD/threads、JSPI、OPFS/DuckDB、WebGPU 可视化、本地 Rust 助手）。
- `ai-investigation`: 内网只读 MCP 工具服务、结构化调查记录、权限过滤、防 Prompt Injection、审计与人工确认边界。
- `investigation-knowledge`: 验证后调查记录的检索、相似案例与排查方法沉淀、复盘草稿、评测基准及脱敏受控数据集导出。

### Modified Capabilities

无。现有本地单人模式能力保持兼容，新能力作为团队模式增量引入；既有 `local-access-security`、`workspace-persistence`、`search-and-pipeline-cache` 的本地行为不被改写，团队模式在新增能力中定义独立的访问、持久化与共享语义。

## Impact

- 后端：新增团队服务模式、授权日志源/分享/调查/报告/标注/协作/知识 API 与 MCP 服务；现有 FastAPI 控制面保留，热点引擎通过 PyO3 调用 Rust 核心。
- 前端：新增分享入口、调查案例与报告工作区、标注/反向链接/时间线、协作编辑、AI 建议与证据引用；日志渲染保留 DOM 虚拟滚动并叠加可选加速与回退。
- 桌面/本地助手：新增可选 Rust 原生助手（mmap/本地索引/搜索），与浏览器 Wasm 共用核心语义。
- 依赖与基础设施：Rust workspace（core/native/wasm/CLI）、Wasm 构建链、中心持久化存储（多用户事件与报告）、内网 AI 节点与 MCP、可选 DuckDB-Wasm/DataFusion/Tantivy/CRDT 库；所有依赖需版本固定、供应链与许可证检查。
- 测试与验证：跨语言共享测试向量、确定性同步/文件变更/故障注入模拟、属性与模糊测试、Criterion 性能基线、30–50 并发压测、Playwright 浏览器特性矩阵与视觉回归、对抗式 Prompt Injection 测试。
- 安全与合规：签名/可撤销链接、角色权限、日志源白名单、脱敏、审计、AI 工具最小权限与输出不可信处理。
