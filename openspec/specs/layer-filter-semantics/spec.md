# layer-filter-semantics Specification

## Purpose

统一处理图层的行号与等级匹配语义：RANGE 按物理行号判定且与其它过滤层及图层顺序无关；LEVEL 以转义整词、大小写不敏感匹配，提供 TRACE 选项并保证过滤与统计一致。

## Requirements

### Requirement: 范围图层按物理行号筛选

`RANGE` 图层 SHALL 使用当前日志行在文件中的 1-based 物理行号判断是否位于 `[start, end]`，不得使用“经过其它过滤层后第 N 行”的自增计数。该结果 MUST 与其它过滤图层的存在及图层排列顺序无关。

#### Scenario: 过滤层只命中范围外行

- **WHEN** 文件共 6 行，FILTER 只命中第 4~6 行，RANGE 配置为 1~3
- **THEN** 可见行为空

#### Scenario: 过滤层与范围交叉

- **WHEN** FILTER 只命中第 1、2、5、6 行，RANGE 配置为 3~4
- **THEN** 可见行为空
- **WHEN** FILTER 只命中第 1、3 行，RANGE 配置为 1~3
- **THEN** 可见行为第 1、3 行（物理 0-based 索引 0、2）

#### Scenario: 图层顺序无关

- **WHEN** 同样的 RANGE 与 FILTER 以任意顺序排列
- **THEN** 可见行集合相同

### Requirement: 等级图层按整词、大小写不敏感匹配且支持 TRACE

`LEVEL` 图层的过滤与统计 SHALL 使用转义后的等级名整词匹配且大小写不敏感；选择空数组时 MUST 隐藏全部行。图层 schema 的选项与默认值 MUST 包含 `TRACE`。

#### Scenario: 整词匹配避免子串误命中

- **WHEN** `levels=["INFO"]`，文件包含 `INFO`、`info`、`INFORMATION`、`debugging`
- **THEN** 仅 `INFO` 与 `info` 行可见

#### Scenario: 统计与过滤一致

- **WHEN** 对包含大小写混合等级的文件执行 LEVEL 图层
- **THEN** `stats_query` 与过滤使用相同的整词/大小写语义，统计计数与可见行数一致

#### Scenario: schema 包含 TRACE

- **WHEN** 读取 `get_layer_registry` 的 LEVEL 条目
- **THEN** ui_schema 的 levels 选项与默认值均包含 `TRACE`

### Requirement: 内置图层缺失配置键使用 schema 默认值

当 `LEVEL` 图层配置缺少 `levels` 键时 MUST 默认使用全部内置等级（`INFO/WARN/ERROR/DEBUG/TRACE/FATAL`），仅当显式提供空数组时隐藏全部行；当 `TIME_RANGE` 配置缺少 `pattern`/`format` 键时 MUST 分别使用默认时间正则 `^(\d{4}-\d{2}-\d{2}\s+\d{2}:\d{2}:\d{2})` 与默认格式 `%Y-%m-%d %H:%M:%S`，显式空串仍表示未启用（no-op），与旧 Component 缺省绑定语义一致。

#### Scenario: TIME_RANGE 仅配置 start

- **WHEN** `TIME_RANGE` 配置为 `{"start":"2025-01-01 00:00:00"}`（未提供 pattern/format）
- **THEN** 按默认正则/格式过滤，2025 年之前行被排除，范围内行保留

#### Scenario: LEVEL 缺省与显式空数组

- **WHEN** `LEVEL` 配置为 `{}`
- **THEN** 含任一内置等级的行可见，无等级文本行不可见
- **WHEN** `LEVEL` 配置为 `{"levels": []}`
- **THEN** 所有行均不可见
