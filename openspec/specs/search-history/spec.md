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

### Requirement: 搜索历史上限在加载与新增时生效

系统 SHALL 在加载搜索历史时按 `settings.searchHistoryLimit`（合法范围 1-200，缺省 50）截断历史并写回存储；用户修改该设置后，下一次新增搜索历史 MUST 立即按新上限截断，不得继续使用旧上限。

#### Scenario: 降低上限后重新加载

- **WHEN** 存储中有 8 条历史且设置为 `searchHistoryLimit=3`
- **THEN** 加载后的历史只保留最新格式规范化后的前 3 条
- **AND** 存储写回同样截断为 3 条

#### Scenario: 会话内修改上限后新增

- **WHEN** 初始上限 50 且已有 20 条历史，用户在设置中把上限改为 5，随后提交新搜索词
- **THEN** 历史立即截断为 5 条
- **AND** 新搜索词位于首位

#### Scenario: 非法上限回退默认

- **WHEN** `searchHistoryLimit` 为非数字等非法值
- **THEN** 回退默认上限 50，新增历史不被截断为空

### Requirement: 会话内修改搜索历史上限即时截断

用户在设置面板降低 `searchHistoryLimit` 时，`useSearchHistory` SHALL 在当前会话立即将已加载的 `searchHistory` 截断到新上限并写回存储，MUST NOT 保留超限条目直到下一次搜索；未超限时不产生额外重渲染或写入。

#### Scenario: 降低上限即时生效

- **WHEN** 已加载历史 8 条（上限 50），用户将设置上限改为 3
- **THEN** 组件重渲染后历史立即只剩前 3 条
- **AND** localStorage 中历史同步截断为 3 条

#### Scenario: 上限未超限

- **WHEN** 当前历史条数不超过设置上限
- **THEN** 保持同一列表引用，不额外写回存储

### Requirement: 搜索历史条目键盘可操作

搜索历史下拉中的条目 SHALL 具备按钮角色与键盘焦点，支持 Enter/Space 选中历史并回填查询；条目内删除按钮 SHALL 声明 `type="button"` 且其键盘/点击操作不得触发历史选择或搜索回调。

#### Scenario: 键盘选择搜索历史

- **WHEN** 搜索历史条目处于焦点且用户按下 Enter 或 Space
- **THEN** 输入框回填该历史查询并调用 `onSearch(query)`

#### Scenario: 删除历史不触发搜索

- **WHEN** 用户点击或键盘激活某历史条目的“删除该搜索历史”按钮
- **THEN** 该条目被移除
- **AND** `onSearch` 不被调用
