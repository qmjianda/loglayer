# search-query-correctness Specification

## Purpose

保证搜索输入语义与实际检索一致：正则参数正确传给 ripgrep，普通字面查询不被隐式改写，计数与定位反映真实匹配。

## Requirements

### Requirement: 正则搜索参数与错误反馈

系统 SHALL 将正则、大小写、整词配置以 ripgrep 可正确解析的参数顺序传递；当 ripgrep 以非 0/1 退出时 SHALL 将错误上报，不得静默返回空匹配。

#### Scenario: 不区分大小写正则

- **WHEN** 用户开启正则且未开启区分大小写，搜索 `Line (0|999990) MATCH`
- **THEN** 返回两条匹配，与直接执行等价 rg 的结果一致

#### Scenario: 正则与整词/大小写组合

- **WHEN** 用户组合开启正则、区分大小写、整词
- **THEN** 匹配集与直接执行等价 rg 的结果一致

#### Scenario: rg 参数错误可见

- **WHEN** 搜索参数导致 rg 以错误码退出
- **THEN** 搜索请求返回错误，而不是显示“无结果”

### Requirement: 字面查询保持原文

系统 SHALL 默认将搜索输入作为原文（或用户显式开启的正则）检索；包含 `=`、`AND`、`OR`、`NOT`、`LIKE` 等词元的普通查询不得被静默改写。

#### Scenario: 等号字面查询

- **WHEN** 文件包含 `status = 500 request failed`，用户未开启正则搜索 `status = 500`
- **THEN** 命中该行

#### Scenario: 布尔词字面查询

- **WHEN** 文件包含 `A AND B` 文本，用户搜索 `A AND B`
- **THEN** 命中该行，不转换为正则

### Requirement: 匹配计数与首条定位

系统 SHALL 以 1 基显示当前匹配序号；没有当前匹配时显示 0/N。搜索完成后 SHALL 自动定位首条匹配，不得依赖可能过期的 matchCount。

#### Scenario: 点击第 10 条结果

- **WHEN** 用户点击搜索结果第 10 条
- **THEN** 计数显示 `10 / N`

#### Scenario: 无当前匹配

- **WHEN** 搜索刚完成但尚未导航
- **THEN** 定位首条匹配并显示 `1 / N`

#### Scenario: 高亮行后新搜索

- **WHEN** 用户先点击某行再发起新搜索
- **THEN** 定位距离该行最近的下一条匹配
