# LogLayer 文档目录

> 面向使用者的快速开始、功能说明和限制请先阅读根目录 [README.md](../README.md)；软件内也提供同内容的“帮助”视图。

## 文档列表

| 文档 | 描述 | 何时阅读 |
|:-----|:-----|:----------|
| **LAYER_DEV_GUIDE.md** | 图层/插件开发指南（Rust 引擎 + 前端渲染器） | 新增或修改图层时 |
| **INDEXING_OPTIMIZATION.md** | 稀疏索引、并行扫描、位图与缓存实现 | 处理索引/查询性能问题时 |
| **TECHNICAL_DECISIONS.md** | 历史 ADR（已冻结，只读，记录重写前决策背景） | 查询早期技术决策背景 |
| **BENCHMARKS.md** | 原生引擎微基准与历史基线 | 发布前核对性能 |
| **../DEPLOY.md** | 单二进制构建、Docker、访问控制与发布 | 部署或打包时 |
| **../tests/e2e/README.md** | 浏览器端到端测试说明 | 验证发布产物 |

## 相关链接

- [AGENTS.md](../AGENTS.md) - 开发规范、架构地图与导航
- [README.md](../README.md) - 用户指南、运行方式、快捷键与限制
- [DEPLOY.md](../DEPLOY.md) - 部署、访问控制与发布
- [openspec/](../openspec/) - 能力规范、活跃变更与归档

## 文件监视读取说明

- 文件监视由前端每约 1.2 秒轮询 `POST /api/check_file_watch` 触发，宿主在会话锁外检查元数据、打开新源并计算计划，再以版本栅栏提交。
- 同一 inode 的尾部追加只扩展稀疏块行目录并扫描新增字节；旧末行被续写时会重新评估受影响的后缀；截断、同大小改写与 inode 替换会重建索引并提升 `watch_generation`。
- `fileWatchUpdated` WebSocket 事件与轮询响应返回同一状态：`sessionId` 区分关闭重开，`revision` 在内容提交时递增，`generation` 在重建时递增，`appendedTotal` 仅在同一代内累计新增物理行；状态为 `updating`、`ready` 或 `unavailable`。
- 旧版本任务完成后若发现 `generation`/元数据/任务序号已变化会被丢弃，不污染当前视图；关闭文件会取消在途任务。
