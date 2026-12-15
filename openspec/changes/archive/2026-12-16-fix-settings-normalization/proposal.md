# Proposal

## Why

`useSettings.normalizeSettings` 只判断 `raw` 是对象，然后直接 `as Partial<AppSettings>` 合并进 React state。localStorage 是外部输入：字段类型错误、数值越界、主题值非法都会进入界面，例如：

- `theme: "neon"` → `data-theme` 非法，主题样式失效；
- `fontSize: "big"` → `--font-size: bigpx`，日志字体异常；
- `showLineNumbers: "false"` → 字符串为真值，设置反向；
- `cacheSizeMB: "x"` → 保存设置时调用缓存接口传入非法值。

这违反持久化边界规范“读取结果视为 unknown，必须显式 normalize 才能进入 React state”。

## What Changes

- `normalizeSettings` 改为逐字段校验：主题枚举、布尔值仅接受 boolean、数值仅接受有限数字并按 UI 范围夹取（字体 10-24、行高 14-40、历史 10-200、缓存 128-16384）。
- 非对象/数组/非法 JSON 回退默认设置；缺失字段使用默认值。
- 新增 `useSettings` 测试覆盖非法 JSON、错误类型、越界数值、合法部分设置与主题解析。

## Capabilities

### New Capabilities

- `settings-persistence-validation`: 应用设置读取时的类型/范围规范化。

### Modified Capabilities

（无）

## Impact

- 前端：`frontend/src/hooks/useSettings.tsx`
- 测试：`frontend/src/hooks/useSettings.test.tsx`
