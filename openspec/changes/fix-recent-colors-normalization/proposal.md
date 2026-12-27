# Proposal

## Why

`layer-interaction`「颜色选择器能力」要求最近使用色全局持久化且最多 8 色、新色置顶去重；持久化边界规范要求 `localStorage` 读取视为不可信输入、坏条目丢弃。

原生 `constants/colors.ts::normalizeRecentColors` 仅 `raw.filter(c => typeof c === 'string' && normalizeColor(c) !== null)`：

- 不把合法 HEX 归一为小写：存储中的 `#EF4444` 原样显示，且 `addRecentColor('#ef4444')` 因大小写不相等无法去重，出现两个视觉相同的最近色；
- 不去重、不截断到 `RECENT_COLORS_LIMIT`（8）：损坏/旧版本存储中的重复项与超过 8 条的颜色全部返回，颜色选择器可展示重复色且读取结果违反 8 色上限。

先红：在 `colors.test.ts` 新增 `脏数据规范化：大小写统一、去重并按 8 色上限截断`，预置含 `#EF4444`/`#ef4444` 重复、大写 HEX、非法字符串、超 8 条及非字符串条目的存储；初始返回大小写混合、重复且 11 条（期望小写去重保留前 8 条）。

## What Changes

- `normalizeRecentColors` 逐条校验：仅接受合法 HEX 字符串，通过 `normalizeColor` 转小写，按 `Set` 去重保留首次出现顺序，达到 `RECENT_COLORS_LIMIT`（8）即停止；非数组/非法条目仍丢弃。
- 既有 `addRecentColor` 继续使用归一后的最近色列表，确保添加同色（含不同大小写）只置顶一次。

## Capabilities

### Modified Capabilities

- `layer-interaction`：最近使用色读取时大小写归一、去重并截断至 8 色上限。

## Impact

- 前端：`frontend/src/constants/colors.ts`、`frontend/src/constants/colors.test.ts`
- 无协议/Rust 变化、不改版本号。
