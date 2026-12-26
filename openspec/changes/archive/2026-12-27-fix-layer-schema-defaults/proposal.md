# Proposal

## Why

旧 Python `Component.__init__` 会把缺失的配置键绑定到 `inputs` 的默认值（即 registry `ui_schema` 默认值），Rust `compile_condition` 在部分内置图层上丢失了缺省值语义：

1. **LEVEL 缺省 levels**：registry 默认 `["INFO","WARN","ERROR","DEBUG","TRACE","FATAL"]`；Rust `levels_from` 对缺失键返回空数组并编译为 `Level { regex: None }`（隐藏全部行），而旧实现 `LevelLayer({})` 应匹配所有内置等级行。显式 `levels: []` 仍需隐藏全部行。
2. **TIME_RANGE 缺省 pattern/format**：registry 默认 pattern `^(\d{4}-\d{2}-\d{2}\s+\d{2}:\d{2}:\d{2})` 与 format `%Y-%m-%d %H:%M:%S`；Rust 在键缺失时视为空串直接 no-op，导致仅配置 `start`/`end` 的 `TIME_RANGE` 图层不过滤（旧 `TimeLayer({"start": ...})` 会使用默认 pattern/format 生效）。

先红：新增 `layers::tests::missing_layer_config_keys_use_schema_defaults`，初始失败：仅含 `start` 的 `TIME_RANGE` 返回 `None`（期望可见 `[1,2]`）。

## What Changes

- `layers.rs` 增加与 registry 一致的默认常量 `DEFAULT_LEVELS`、`DEFAULT_TIME_RANGE_PATTERN`、`DEFAULT_TIME_RANGE_FORMAT`。
- `LEVEL` 仅在 `levels` 键缺失（`None`）时使用全部默认等级；显式空数组/非法值保持原语义（隐藏全部）。
- `TIME_RANGE` 仅在 `pattern`/`format` 键缺失时使用默认正则/格式；显式空串保持 no-op（与原 Component 显式覆盖一致）。
- 新增核心回归测试覆盖 TIME_RANGE 缺省、LEVEL 缺省与显式空数组合法语义。

## Capabilities

### Modified Capabilities

- `layer-filter-semantics`：内置 LEVEL / TIME_RANGE 图层缺失配置键时遵循 registry 默认值，与旧 Component/前端 schema 兼容。

## Impact

- 核心：`crates/loglayer-core/src/layers.rs`
- 协议/前端无变化、不改版本号。
