# level-renderer-caching Specification

## Purpose

约定 LEVEL 渲染器跨可见行/多次渲染复用有界缓存的级别匹配正则，保持配色/整词/大小写语义不变，并确保整词高亮区间仅覆盖匹配文本本身。

## Requirements

### Requirement: LEVEL 渲染器复用编译后的级别匹配正则

LEVEL 渲染器 SHALL 通过有界 LRU 缓存（上限 64）按级别复用编译后的整词正则（字面量转义、大小写不敏感、全局），跨可见行/多次渲染不得重复构造相同级别的 RegExp。缓存命中 MUST 刷新该级别的最近使用序；缓存已满且需要插入新级别时 MUST 淘汰最久未被使用的级别。

#### Scenario: 相同级别复用

- **WHEN** 连续两次获取 `getLevelMatcher("ERROR")`
- **THEN** 返回 MUST 为同一 RegExp 实例
- **AND** `getLevelMatcher("ERROR")` 与 `getLevelMatcher("WARN")` MUST 为不同实例

#### Scenario: 缓存满时按 LRU 淘汰

- **WHEN** 缓存已满且其中一个较旧级别在近期被再次命中，随后插入新的级别
- **THEN** 近期命中的级别 MUST 仍保留为同一 RegExp 实例
- **AND** 最久未被使用的级别 MUST 被淘汰（再次获取返回新构造的实例）

#### Scenario: 多次渲染状态不串扰

- **WHEN** 对包含多个 ERROR/WARN 的行连续调用两次 LEVEL 渲染
- **THEN** 两次返回的 segments 区间与颜色 MUST 完全一致（共享正则的 `lastIndex` 被正确重置）

#### Scenario: 字面量级别安全匹配

- **WHEN** 级别字符串包含正则元字符（如 `E+R`）
- **THEN** MUST 按字面量匹配，不得把元字符当作正则语法

### Requirement: LEVEL 渲染语义保持不变

LEVEL 渲染器 SHALL 保持默认级别配色、整词匹配、大小写不敏感与 `config.levels` 仅着色指定级别；`levels` 非数组时安全回退默认级别列表，非字符串/空级别条目跳过。

#### Scenario: 默认整词与大小写不敏感

- **WHEN** 行内容为 `error [ERROR] ERRORS`
- **THEN** `error` 与 `[ERROR]` 均按 ERROR 红色高亮，`ERRORS` 中的子串不高亮

#### Scenario: 自定义级别

- **WHEN** 配置 `levels=["WARN"]`
- **THEN** 仅 WARN 级别产出 segments，ERROR 不产出

#### Scenario: 非法 levels 回退

- **WHEN** 配置 `levels="bad"`（非数组）
- **THEN** 渲染器按默认级别列表工作且不抛错

### Requirement: 整词高亮区间不含前导分隔符

HIGHLIGHT 与 LEVEL 的整词匹配区间 MUST 仅覆盖匹配文本本身，不得包含前导空白或标点分隔符。

#### Scenario: 中段整词匹配

- **WHEN** HIGHLIGHT 以 `wholeWord=true`、`query="cat"` 渲染 `cat scatter cat`
- **THEN** segments 区间 MUST 为 `[[0, 3], [12, 15]]`
