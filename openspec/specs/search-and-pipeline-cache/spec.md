# search-and-pipeline-cache Specification

## Purpose
TBD - created by archiving change logviewer-architecture-revamp. Update Purpose after archive.

## Requirements

### Requirement: 条件结果独立复用

系统 SHALL 按源版本与规范化条件/显示规则分别复用结果：只修改搜索词时 MUST 复用未变化的过滤与显示条件结果，只修改过滤或显示规则时 MUST 复用未变化的搜索匹配结果；所有结果的组合仍 MUST 等于对当前条件集合的整体计算。

#### Scenario: 只改搜索词

- **WHEN** 用户仅修改搜索词而其他过滤条件与源版本不变
- **THEN** 系统复用其他条件的结果，仅计算新的搜索匹配
- **AND** 最终可见行集与整体重算一致

#### Scenario: 只改过滤或显示规则

- **WHEN** 用户仅修改级别/时间/JSON 过滤或高亮规则
- **THEN** 搜索匹配结果可复用，不重新扫描全文件
- **AND** 可见行集或渲染段与整体重算一致

### Requirement: 搜索按需计算与即时高亮

用户输入搜索词时，前端 SHALL 继续对可见行即时高亮；后端搜索匹配 SHALL 在需要导航、计数或过滤结果时按需计算并返回，不得因每次按键触达全文件扫描。

#### Scenario: 输入搜索词不触发全文件扫描

- **WHEN** 用户逐步在查找条输入搜索词
- **THEN** 可见行高亮即时更新
- **AND** 后端不因每次输入触发全文件搜索

#### Scenario: 导航时计算匹配

- **WHEN** 用户按 `F3` 或请求跳转到匹配
- **THEN** 后端返回（或复用）该查询的匹配结果并完成跳转

### Requirement: 版本化内存结果复用

系统 SHALL 以源版本与查询/显示计划标识复用内存中的结果；相同源版本与相同计划再次请求 MUST 直接复用结果，源版本变化（追加、截断、替换、编码切换）或计划变化 MUST 视为未命中，且不得读取磁盘派生缓存。结果存储 MUST 使用物理行号语义，导航时再换算为可见索引。

#### Scenario: 相同查询再次请求

- **WHEN** 对同一源版本以相同计划再次请求匹配或可见行结果
- **THEN** 直接返回内存中已有结果，不重新扫描源文件

#### Scenario: 源版本变化使旧结果失效

- **WHEN** 文件追加或被替换后请求相同查询
- **THEN** 新版本重新计算，旧版本结果不被命中
- **AND** 结果不来自任何持久化缓存数据库

#### Scenario: 物理行号语义

- **WHEN** 过滤条件变化后相同的搜索匹配结果被复用
- **THEN** 匹配仍按物理行号存储，并能正确换算为新的可见行索引

### Requirement: 查询任务取消与替换

系统 SHALL 支持查询任务的取消与替换：同一会话的新请求 MUST 取代仍运行的旧请求并取消后者，旧请求 MUST NOT 提交结果或占用资源；取消与过期错误按协议错误分类返回。

#### Scenario: 快速连续修改查询

- **WHEN** 用户快速连续修改搜索或过滤条件
- **THEN** 仅最后一次请求的结果被应用
- **AND** 前序请求被取消且资源释放

#### Scenario: 取消后的资源

- **WHEN** 正在全文件扫描的任务被取消
- **THEN** 其扫描线程/缓冲区被及时释放且不产生僵尸任务

### Requirement: 计划缓存键忽略 UI 元数据并规范化配置键序

版本化内存结果复用的计划标识 MUST 仅由影响计划结果的功能字段构成：按图层顺序包含每层的 `type`、`enabled` 与 `config`，并递归排序配置对象键；MUST 忽略图层 `id`、`name`、`isCollapsed`、`isLocked`、`isSystemManaged`、`groupId` 等 UI 元数据。功能配置、图层顺序或启用状态变化 MUST 视为计划变化；UI 元数据变化 MUST 命中同一缓存条目并复用既有结果。

#### Scenario: 仅修改 UI 元数据命中缓存

- **WHEN** 同一源版本先以某功能图层配置执行 `ApplyView`，随后仅更改该图层的 id/名称/折叠/锁定/分组/系统托管标记再次执行 `ApplyView`
- **THEN** 第二次不重新计算计划，诊断 `cacheStats.pipeline` 的 `computed` 不增加且 `memory_hit` 增加 1

#### Scenario: 配置键序不同但语义相同

- **WHEN** 两个图层配置对象仅 JSON 键顺序（含嵌套对象）不同
- **THEN** 规范化图层键相同；启用状态、配置值或图层顺序不同则键不同

### Requirement: 计划缓存键排除纯渲染层

计划缓存标识 MUST 仅纳入影响可见性/搜索匹配的图层；纯渲染显示层（`HIGHLIGHT`、`ROWTINT`、`JSON_FIELD_HIGHLIGHT`、`JSON_STRUCTURED`、`BOOKMARK`、`FOLDER`）的增删或配置变化 MUST NOT 改变计划缓存键，MUST 复用已有计划结果；同时 `CommitPlan` MUST 以最新图层配置更新渲染层，使新样式立即生效。同时影响可见性的 `LEVEL` 等过滤图层配置变化 MUST 继续使计划键不同。未知图层类型继续保守纳入键以避免错误复用。

#### Scenario: 仅修改渲染层配置命中计划缓存

- **WHEN** 同一源版本与过滤层下修改 HIGHLIGHT 查询/颜色并增加 ROWTINT 后再次 `ApplyView`
- **THEN** 诊断 `cacheStats.pipeline` 的 `computed` 不增加且 `memory_hit` 增加 1
- **AND** 后续读取的可见行段包含新高亮颜色 token、行样式包含新 rowtint token

#### Scenario: 过滤层配置变化仍使计划键不同

- **WHEN** `LEVEL` 配置从 `["ERROR"]` 变为 `["WARN"]`
- **THEN** 规范化图层计划键不同，计划须重新计算
