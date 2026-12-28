# 图层与插件开发指南

LogLayer 的图层执行已迁移到 Rust 原生引擎（`crates/loglayer-core/src/layers.rs`），
前端只保留渲染器注册表用于视觉图层。旧 Python 图层/插件 ABI 已移除。

## 内置图层语义

图层配置通过 `layers_json` 传入 `sync_all` / `sync_layers`，每条包含 `id`、`type`、`name`、`enabled`、`config`：

| 类别 | type | 配置与语义 |
| --- | --- | --- |
| 过滤 | `FILTER` | `query`、`regex`、`caseSensitive`、`wholeWord`、`invert` |
| 过滤 | `LEVEL` | `levels`（ERROR/WARN/INFO/DEBUG/TRACE/FATAL，按词边界大小写不敏感） |
| 过滤 | `RANGE` | `start`/`end`（物理行号闭区间） |
| 过滤 | `JSON_FIELD` | `field`（点路径/字面点号键/数组下标）、`operator`（equals/contains/regex/exists/gt/lt）、`value`、`ignoreCase`；`gt`/`lt` 与数值 `equals` 的阈值必须为有限数值（`1e999`/`inf`/`NaN` 按无效配置 no-op，前端校验同步提示） |
| 过滤 | `TIME_RANGE` | `pattern`、`format`、`start`/`end`（自定义正则捕获 + 时间格式） |
| 过滤 | `TIME_RANGE_FILTER` | `start_time`/`end_time`、`time_format`（auto/unix）、`exclude_outside_range` |
| 过滤 | `RELATIVE_TIME_FILTER` | `value`、`unit`（minutes/hours/days）、`anchor`（latest/now）、`exclude_older` |
| 转换 | `TRANSFORM` / `REPLACE` | `find`/`replace`、`find_regex`、`find_caseSensitive`、`find_wholeWord`（仅改变显示/导出内容，不改源文件） |
| 转换 | `demo.basics:anonymize` | 将 IPv4 替换为 `[MASKED]` |
| 渲染 | `HIGHLIGHT`、`ROWTINT` 等 | 元数据在 `registry.json`，由前端 `frontend/src/rendering/` 计算显示段/行背景 |

正则语法：后端 Rust 引擎支持起始全局内联标志 `(?i)`/`(?-i)`/`(?m)`/`(?s)` 与命名捕获组 `(?P<name>...)`；前端本地高亮、搜索结果行高亮与渲染图层校验经共享 `utils/regexCompat.ts` 等价转换后同样支持，JS 无法等价表示的作用域/扩展标志（如 `(?x)`、中间位置改标志）在本地高亮按错误隔离降级（后端引擎渲染不受影响）。

内置图层的 UI 元数据（表单 schema、图标、分类）由
`crates/loglayer-local/src/registry.json` 提供，widget 元数据由 `widgets.json` 提供，
前端通过 RPC `get_layer_registry` 与 `get_ui_widgets` 读取。

## 新增数据层（过滤/转换）

1. 在 `crates/loglayer-core/src/plan.rs`/`layers.rs` 增加条件或转换语义，保持 `VisibilityCondition` 封闭枚举与 AND 组合规则。
2. 在 `crates/loglayer-local/src/registry.json` 注册元数据与 `ui_schema`。
3. 为语义写 Rust 单测/属性对拍（`crates/loglayer-core/src/layers.rs` / `plan.rs`）；涉及预览/导出时同步更新同断言。
4. 运行 `cargo test --workspace` 与 `npm run e2e`。

## 新增渲染层

前端渲染器位于 `frontend/src/rendering/registry.ts` 与 `ruleEngine.ts`，按图层配置对可见行计算
segments/rowStyle；单条规则异常被隔离，不影响其它图层。新增视觉图层时：
- 在 `registry.json` 提供配置 schema；
- 在 `frontend/src/rendering/` 注册渲染器并补充 Vitest 组件/规则测试；
- 保持主题色从 CSS token 映射，不在渲染层硬编码颜色。

## 插件边界

- 核心不加载 Python 脚本；插件槽位与相关 UI 入口保留（满足 `ui-interaction-preservation`）。
- 当前内置 demo 插件能力（`demo.basics:anonymize`、`demo.basics:system-stats`）由静态注册表提供。
- 未来外部扩展通过可选 sidecar（JSON-RPC/stdio）接入，不进入核心状态机或热路径；不保证旧 Python 插件兼容。
