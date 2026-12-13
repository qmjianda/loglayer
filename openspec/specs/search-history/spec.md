# search-history Specification

## Purpose

搜索历史以单一对象格式持久化，旧版字符串数据在读取时自动迁移；损坏或非数组数据回退为空历史，保证搜索面板与整个应用不会因历史数据异常而崩溃。

## Requirements

### Requirement: 搜索历史持久化格式单一

系统 SHALL 只由一个数据所有者以 `{ query, timestamp, config }` 对象数组格式读写 `loglayer_search_history`；其他搜索逻辑不得向同一 key 写入字符串数组或覆盖该格式。

#### Scenario: 搜索提交不污染历史格式

- **WHEN** 用户在搜索框输入并提交搜索词
- **THEN** `loglayer_search_history` 中仍为对象数组格式
- **AND** 已有历史条目的 `query` / `config` 不被覆盖

### Requirement: 旧版搜索历史自动迁移与容错

系统 SHALL 在读取持久化搜索历史时校验条目形状：字符串条目转换为带默认 `config` 的对象，缺失或非法 `config` 补齐默认值，非数组或无法解析的数据回退为空历史；迁移后的对象格式 SHALL 写回存储。

#### Scenario: 旧版字符串历史可正常展示

- **WHEN** localStorage 中 `loglayer_search_history` 为 `["ERROR", "WARN"]`
- **THEN** 搜索面板加载历史后显示 `ERROR` 与 `WARN`
- **AND** 每条历史具有默认的 `regex: false`、`caseSensitive: false`、`wholeWord: false` 配置
- **AND** 页面不出现未捕获渲染异常

#### Scenario: 缺失 config 的历史条目补齐默认值

- **WHEN** 存储中的条目为 `{ "query": "timeout", "timestamp": 1 }`
- **THEN** 该条目被接受并补齐默认 `config`
- **AND** 历史下拉可正常渲染该条目

#### Scenario: 损坏数据回退为空历史

- **WHEN** `loglayer_search_history` 不是合法 JSON 或解析结果不是数组
- **THEN** 搜索历史按空列表处理
- **AND** 应用继续正常渲染，不抛出未捕获异常

#### Scenario: 历史条数设置非法时回退默认上限

- **WHEN** `loglayer_settings.searchHistoryLimit` 不是有效正整数
- **THEN** 历史条数上限回退为默认值（1–200 范围内的有效值）
- **AND** 新增搜索历史不会被立即截断为空列表
