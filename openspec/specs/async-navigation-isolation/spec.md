# async-navigation-isolation Specification

## Purpose
TBD - created by archiving change fix-async-nav-stale-file. Update Purpose after archive.

## Requirements

### Requirement: 异步书签导航响应按文件隔离

F2/Shift+F2 书签导航与书签跳转在等待后端索引换算、隐藏段展开与定位期间，若用户切换文件或组件卸载，SHALL 丢弃迟到的旧响应，MUST NOT 将旧文件显示行索引/布局更新应用到新文件的滚动/高亮状态或调用跳转回调；同文件正常导航行为保持不变，索引非法仍忽略。

#### Scenario: F2 等待期间切换文件

- **WHEN** 在文件 A 按 F2 发起最近书签查询或隐藏段展开定位，响应返回前切换到文件 B
- **THEN** A 的迟到响应不调用 `setScrollToIndex` / `setHighlightedIndex` / `setHighlightedPhysical`

#### Scenario: 书签跳转等待期间切换文件

- **WHEN** 在文件 A 点击书签跳转，隐藏段展开/物理行定位请求返回前切换到文件 B
- **THEN** 迟到的显示行索引与布局不触发 `onJump`，不更新当前文件布局

#### Scenario: 同文件正常导航

- **WHEN** 未切换文件且查询返回合法物理行/显示行索引
- **THEN** 正常展开（如需）、滚动/高亮到目标行（无书签索引时保持不变）

### Requirement: 搜索导航异步响应按文件与面板隔离

F3/Shift+F3 搜索匹配导航与搜索结果 rank 跳转在等待后端解析物理行、展开隐藏段与定位期间，若用户切换文件或面板，SHALL 丢弃迟到的旧响应并返回 -1，MUST NOT 更新面板 `currentMatchRank` 或将旧文件行索引交给调用方滚动当前文件；同文件正常导航保持不变。

#### Scenario: F3 导航等待期间切换文件

- **WHEN** 在文件 A 面板 P1 发起下一匹配导航，物理行解析/展开请求返回前切换到文件 B 面板 P2
- **THEN** 调用返回 -1
- **AND** 不滚动当前文件，P1 的 rank 保持不变

#### Scenario: rank 跳转等待期间切换文件

- **WHEN** 在文件 A 点击结果跳转 rank 2，物理行解析/展开请求返回前切换到文件 B
- **THEN** 调用返回 -1
- **AND** P1 的 `currentMatchRank` 不被更新

### Requirement: 连续书签导航请求乱序丢弃

用户快速连续触发 F2/Shift+F2 书签导航时，多个 `getNearestBookmarkIndex` 请求可能乱序返回；系统 SHALL 仅应用最后一次导航请求的结果，较早请求的迟到响应 MUST 被丢弃，不得覆盖最新滚动/高亮目标。

#### Scenario: 乱序返回

- **WHEN** 用户先按 F2（请求 1 挂起）再按 Shift+F2（请求 2 挂起），请求 2 先返回目标 2，随后请求 1 返回目标 5
- **THEN** 状态应用到目标 2
- **AND** 请求 1 的迟到结果不调用 `setScrollToIndex` / `setHighlightedIndex`

#### Scenario: 旧文件请求

- **WHEN** 导航等待期间切换文件或组件卸载
- **THEN** 旧请求结果被丢弃（沿用文件隔离契约）

### Requirement: 搜索导航乱序与搜索条件变化丢弃

连续触发搜索导航（F3/Shift+F3 或结果 rank 跳转）时，系统 SHALL 仅应用最新请求结果，较早请求的迟到响应 MUST 返回 -1 且不更新面板 `currentMatchRank`/`currentMatchIndex`；导航等待期间搜索词或搜索配置变化时，旧查询响应 MUST 被丢弃。

#### Scenario: 连续导航乱序返回

- **WHEN** 同一面板连续发起两次 `findNextSearchMatch`，第二次先返回 rank 2/index 20，第一次后返回 rank 5
- **THEN** 第二次请求返回 20 并写入 rank 2
- **AND** 第一次请求返回 -1，不覆盖 rank 2/index 20

#### Scenario: 等待期间修改搜索词

- **WHEN** 导航请求等待 `getNearestSearchRank` 返回期间用户把查询词从 ERROR 改为 WARN
- **THEN** 旧请求返回 -1
- **AND** 不再调用 `getSearchMatchIndex`，面板 rank 保持未导航状态
