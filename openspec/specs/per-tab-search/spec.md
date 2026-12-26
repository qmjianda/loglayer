# per-tab-search Specification

## Purpose
TBD - created by archiving change logviewer-architecture-revamp. Update Purpose after archive.

## Requirements

### Requirement: 面板级独立搜索状态
系统 SHALL 以面板（Tab）为单位维护独立搜索状态，包括搜索词、搜索配置（大小写/整词/正则/模式）、当前匹配位置（rank）；切换面板时各自状态互不干扰，切换后自动恢复该面板上次的搜索词与导航位置。搜索高亮、匹配计数、当前匹配导航与匹配行样式 SHALL 按**本面板**的完整搜索配置（含大小写、整词、正则）计算，前后端语义一致，不使用激活面板的搜索状态。

#### Scenario: 各面板独立搜索词
- **WHEN** 面板 A 搜索 "error" 后切换到面板 B 搜索 "timeout"
- **THEN** 面板 B 的搜索状态独立生效
- **AND** 切回面板 A 后仍显示 "error" 及其匹配状态

#### Scenario: 面板间互不干扰
- **WHEN** 在面板 B 按 F3 导航匹配
- **THEN** 面板 A 的当前匹配位置保持不变

#### Scenario: 切换面板恢复状态
- **WHEN** 从面板 A 切走再切回
- **THEN** 面板 A 恢复其搜索词、配置与当前匹配位置

#### Scenario: 分屏时非激活面板按自身搜索词渲染高亮
- **WHEN** 面板 A 与面板 B 分屏显示，面板 A 搜索 "error" 且处于激活态，面板 B 搜索 "timeout" 处于非激活态
- **THEN** 面板 A 的行内仅 "error" 被高亮
- **AND** 面板 B 的行内仅 "timeout" 被高亮，不使用面板 A 的搜索词

#### Scenario: 面板可见性独立记忆
- **WHEN** 面板 A 展开 find widget 后切换到面板 B，再切回面板 A
- **THEN** 面板 A 的 find widget 可见性恢复为展开状态（面板 B 的可见性不受影响）

#### Scenario: 整词配置参与匹配集与计数
- **WHEN** 文件中同时存在 `ERROR` 与 `ERROR_CODE`，用户以整词模式搜索 `ERROR`
- **THEN** 匹配计数只包含整词 `ERROR` 所在行，不包含 `ERROR_CODE` 所在行

#### Scenario: 整词配置参与导航
- **WHEN** 用户以整词模式搜索 `ERROR` 并按 Enter/F3 逐个导航
- **THEN** 导航只停留在整词匹配的行，不跳到 `ERROR_CODE` 等子串命中行

#### Scenario: 整词与大小写/正则组合一致
- **WHEN** 用户组合开启整词、大小写或正则选项后发起搜索
- **THEN** 匹配集、匹配计数、当前匹配导航与行内高亮使用同一组配置，结果一致

### Requirement: 状态与面板生命周期绑定
系统 SHALL 将搜索状态与 dockview 面板生命周期绑定：面板关闭时销毁其搜索状态，布局恢复（面板 id 稳定）时状态可重新关联。

#### Scenario: 关闭面板销毁状态
- **WHEN** 用户关闭一个面板
- **THEN** 该面板的搜索状态被释放，不再占用内存

#### Scenario: 布局恢复后状态重挂
- **WHEN** 应用重启并按持久化布局恢复面板
- **THEN** 面板 id 稳定，搜索状态按面板 id 正确关联

### Requirement: 搜索交互对齐 VSCode
系统 SHALL 提供与 VSCode 对齐的搜索交互：Enter/Shift+Enter 下/上一个匹配、F3/Shift+F3 循环、Esc 两段式（第一次收起查找条保留高亮，第二次清空搜索）、无匹配时红框与"无结果"提示。

#### Scenario: Esc 两段式关闭
- **WHEN** 用户按下 Esc 且查找条展开
- **THEN** 查找条收起，搜索词与匹配高亮保留
- **AND** 再次按 Esc 时搜索被清空

#### Scenario: 无匹配提示
- **WHEN** 搜索词在当前文件中无任何匹配
- **THEN** 查找条显示"无结果"提示且输入框呈错误态样式

#### Scenario: F3 循环导航
- **WHEN** 用户在最后一个匹配处按 F3
- **THEN** 跳转到第一个匹配（循环）

### Requirement: 当前匹配与其它匹配异色
系统 SHALL 以不同视觉区分当前匹配与其他匹配：当前匹配使用强调色，其他匹配使用常规高亮色，使导航位置一目了然。

#### Scenario: 当前匹配强调色
- **WHEN** 存在多个匹配且导航到其中一个
- **THEN** 当前匹配以强调色显示，其余匹配以常规高亮色显示

#### Scenario: 导航更新当前匹配
- **WHEN** 用户按 Enter 跳转到下一个匹配
- **THEN** 强调色移动到新的当前匹配

### Requirement: 跳转行为
系统 SHALL 在导航到搜索匹配时遵循 jump-navigation 定位契约：匹配行完整可见且不在视口边缘安全区内（距顶部与底部均超过约 1 行）时，不滚动日志视图，仅更新高亮；匹配行贴近视口边缘（约 1 行安全区内）或完全在视口外时，滚动日志视图使匹配行定位到视口正中并高亮当前行，跳转后匹配文本可见。

#### Scenario: 匹配行可见时不滚动
- **WHEN** 用户导航到一个匹配，且该匹配行完整可见、距视口顶部与底部均超过 1 行
- **THEN** 日志视图不发生滚动
- **AND** 当前行以高亮标记，匹配文本可见

#### Scenario: 匹配行贴近边缘或不可见时居中
- **WHEN** 用户导航到一个匹配，且该匹配行贴近视口顶部或底部（1 行安全区内）或完全不可见
- **THEN** 日志视图滚动使匹配行定位到视口正中
- **AND** 当前行以高亮标记，匹配文本可见

### Requirement: 侧边栏搜索输入跟随活动面板

系统 SHALL 让侧边栏搜索输入随激活面板的搜索词同步；切换面板不得用旧输入覆盖目标面板的查询或重置其导航位置。

#### Scenario: 切换 tab 不串写查询

- **WHEN** 面板 A 搜索 `ERROR`，切到搜索 `WARN` 的面板 B
- **THEN** 侧边栏输入显示 `WARN`
- **AND** 面板 A 仍保存 `ERROR`，面板 B 仍保存 `WARN`

#### Scenario: 切回恢复

- **WHEN** 从面板 B 切回面板 A
- **THEN** 输入显示 `ERROR`，当前匹配位置保持

#### Scenario: 外部搜索同步

- **WHEN** 通过 find widget 或命令改变某面板搜索词
- **THEN** 侧边栏输入同步显示该词

### Requirement: 切换面板时防抖上下文隔离

搜索防抖 SHALL 按面板上下文隔离：`useSearch` 以激活面板 id 作为防抖 reset key，切换面板时 MUST 立即采用目标面板当前查询，不得沿用上一面板的防抖值。切回已访问面板时 MUST 保留其 `currentMatchRank/currentMatchIndex` 与 `isSearching` 状态（仅当该面板自身查询真正变化时才重置导航位置）；后端同步 MUST 使用目标面板当前查询。

#### Scenario: 切回面板保留导航位置

- **WHEN** 面板 p2 查询为 beta 且当前匹配 rank=1，用户切到 p1 再切回 p2
- **THEN** p2 的 currentMatchRank 仍为 1、currentMatchIndex 保持不变
- **AND** 不因切换面板进入 isSearching=true

#### Scenario: 防抖按面板上下文切换

- **WHEN** `useDebouncedValue` 的 resetKey 从 p1 变为 p2 且值从 alpha 变为 beta
- **THEN** 立即返回 beta，不等待防抖窗口
- **AND** 在 p2 内继续输入仍按原防抖延迟更新

### Requirement: 整词匹配在各路径与编码下使用统一 Unicode 词边界

整词匹配（`wholeWord`）在 FILTER 过滤、单文件搜索、工作区搜索、行内 HIGHLIGHT/ROWTINT/LEVEL 渲染及多编码解码中 MUST 使用同一词字符定义（Unicode 字母数字与 `_`）；全角/中文标点等非词字符构成边界，CJK 表意文字与 ASCII 字母数字/下划线相邻不构成边界。对 GBK/Big5/Shift_JIS/UTF-16 等编码，整词与 ASCII 查询 MUST 基于解码后的字符判断，不得把多字节尾字节或高字节误当词字符或匹配位置。

#### Scenario: UTF-8 中文与全角标点边界

- **WHEN** UTF-8 文件包含 `发生ERROR报错`、`，ERROR！`、`ERROR_CODE`、`ERROR plain`，以整词搜索 `ERROR`
- **THEN** 单文件搜索、工作区搜索与 FILTER 图层结果均为仅 `，ERROR！` 与 `ERROR plain` 两行
- **AND** 行内高亮仅标记这两行的 `ERROR`

#### Scenario: 渲染整词与搜索一致

- **WHEN** 对 `发生ERROR报错` 与 `，ERROR！` 应用整词 `ERROR` 的 HIGHLIGHT 或 LEVEL 渲染
- **THEN** 前者不产生高亮段，后者产生覆盖 `ERROR` 本身的段

#### Scenario: 非 UTF-8 编码整词解码后匹配

- **WHEN** 打开 GBK 编码文件，内容为 `，ERROR！` 与 `ERROR_CODE` 两行，以整词搜索 `ERROR`
- **THEN** 仅第一行命中（全角标点边界，第二行下划线非边界）

### Requirement: 前端整词匹配使用与后端一致的 Unicode 词边界

前端渲染器（HIGHLIGHT、ROWTINT、LEVEL、即时搜索高亮）在 `wholeWord` 模式下 MUST 将 Unicode 字母/数字/`_` 视为词字符；CJK 表意文字相邻不构成边界，全角标点等非词字符构成边界，且匹配区间仅覆盖匹配文本本身。环境不支持 Unicode 属性转义时 MUST 降级而不抛错。

#### Scenario: 中文词内不误高亮

- **WHEN** 前端 `renderWithIsolation('HIGHLIGHT', '发生ERROR报错', { query: 'ERROR', wholeWord: true })` 或 `LEVEL` 渲染 `错误ERROR报错`
- **THEN** 不产生高亮段，`ROWTINT` 不产生行样式

#### Scenario: 全角标点构成边界

- **WHEN** 前端对 `，ERROR！` 执行整词 `ERROR` 的 HIGHLIGHT 或 LEVEL 渲染
- **THEN** 仅产生覆盖 `ERROR` 自身的段（`[1,6]`），不包含全角标点

### Requirement: TRANSFORM 整词替换使用统一 Unicode 词边界

`TRANSFORM`/`REPLACE` 图层在 `wholeWord=true` 时 MUST 以匹配区间前后字符是否为 `is_word_char`（Unicode 字母数字或 `_`）判断边界，前后均非词字符才替换；MUST NOT 使用 `\\b` 包裹正则导致首尾非词字符模式漏替换或词内片段误替换。边界合法时替换模板 MUST 继续按捕获组/转义语义展开；CJK 相邻与全角标点边界 MUST 与搜索/FILTER/HIGHLIGHT 语义一致。

#### Scenario: 首尾非词字符整词替换

- **WHEN** 配置 `find=".log"`、`wholeWord=true`，内容为 `a .log file`
- **THEN** 替换为 `a X file`；内容 `foo.log` 中匹配紧邻词字符 `o`，不得替换
- **AND** `find="ERROR!"` 对 `say ERROR! now` 替换为 `say X now`，对 `ERROR!MORE` 不替换

#### Scenario: CJK 与全角标点边界及捕获组

- **WHEN** `find="ERROR"`、`wholeWord=true` 作用于 `发生ERROR报错` 与 `，ERROR！`
- **THEN** 前者不替换、后者替换为 `，X！`（全角标点为非词字符）
- **AND** `find="id=(\\d+)"`、`regex=true`、`replace="uid=$1"`、`wholeWord=true` 对 `id=42 ok` 替换为 `uid=42 ok`
