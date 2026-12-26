# LogLayer 文档目录

> 面向使用者的快速开始、功能说明和限制请先阅读根目录 [README.md](../README.md)；软件内也提供同内容的“帮助”视图。

## 文档列表

| 文档 | 描述 | 何时阅读 |
|:-----|:-----|:----------|
| **LAYER_DEV_GUIDE.md** | 图层/插件开发指南 | 新增或修改图层时 |
| **INVALID_LOG_FILE_CONVERSION.md** | 非法日志文件严格校验、前端确认、受管转换与来源追溯 | 处理编码/非法文本/转换问题时 |
| **INDEXING_OPTIMIZATION.md** | 索引性能优化方案 | 处理索引性能问题时 |
| **TECHNICAL_DECISIONS.md** | 历史 ADR（已冻结，只读） | 查询早期技术决策背景 |
| **BENCHMARKS.md** | 索引、搜索和端到端性能基准 | 发布前核对性能 |
| **../DEPLOY.md** | Docker、离线包、独立程序和插件部署 | 打包或部署 Release |
| **../tests/e2e/README.md** | 浏览器端到端测试说明 | 验证发布产物 |

## 相关链接

- [AGENTS.md](../AGENTS.md) - 开发规范、架构地图与导航
- [README.md](../README.md) - 用户指南、运行方式、快捷键与限制
- [DEPLOY.md](../DEPLOY.md) - 部署与打包指南
- [openspec/](../openspec/) - 能力规范、活跃变更与归档
- [openspec/backlog.md](../openspec/backlog.md) - 待决策项

## 文件监视读取说明

普通日志会话继续使用独占的 mmap 映射；切入监视读取后，已在运行的索引任务和读请求退出，再释放映射，改用会话独占的文件句柄批量读取。每次读取限定在已提交的文件范围内：例如原末行被续写时，旧视图依然只读到原 EOF。遇到短读或无法确认旧范围仍对应原内容，后端返回 `file_view_unavailable`，而不是把新字节填进旧索引。

轮询结合文件身份、大小、高精度时间及文件头和原 EOF 附近的固定大小样本判断变化。样本不是完整性校验，不能发现所有发生在轮询间隙、又绕过采样范围的同文件改写。仅按大小校验的旧索引缓存不作为追加基线，首次监视需要重建。

Windows 监视句柄允许将旧日志改名后在原路径创建新日志。Windows 的 `os.replace` 仍可能拒绝覆盖已打开的目标文件；建议写入方采用“先改名、后新建”的轮转方式。

`POST /api/check_file_watch` 接收已打开文件的 `file_id`，启动或合并一次后台检查，返回最近状态。`fileWatchUpdated` WebSocket 事件返回相同结构；断线可用轮询结果对账。`sessionId` 区分关闭重开，`revision` 在内容提交时递增，`generation` 在重建时递增，`appendedTotal` 仅在同一代内累计新增物理行。状态为 `updating`、`ready` 或 `unavailable`；状态可在同一内容版本内变化，不能仅按 `revision` 忽略状态转换。`rawLineCount`、`lineCount`、`matchCount` 和 `size` 描述最后一次提交的结果。

---

*最后更新: 2026-11-19*
