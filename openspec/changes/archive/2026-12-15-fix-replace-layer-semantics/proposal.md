# Proposal

## Why

替换图层（TRANSFORM）的配置 UI 提供正则、区分大小写、整词匹配开关，并提示“支持 `$1, $2` 引用”，但后端实现直接执行 `re.sub(self.find, self.replace or "", content)`：所有开关都被忽略（默认把字面量当正则、强制区分大小写、无整词匹配），`$1` 被原样输出。用户按界面提示做脱敏/规范化时会得到错误结果，且没有任何反馈。

## What Changes

- `ReplaceLayer` 遵循搜索开关：`regex=false` 按字面量匹配（`re.escape`）；`caseSensitive=false` 默认忽略大小写；`wholeWord=true` 仅替换完整词。
- 替换串支持 `$1`、`${1}`、`$0` 捕获引用与 `$$` 字面 `$`，同时保留 Python `\1`/`\g<1>` 写法。
- 空查找内容、非法正则或非法替换引用保持原行不变，不抛错。
- 新增替换图层单元测试，并更新 README / 帮助页说明。

## Capabilities

### New Capabilities

- `replace-layer-filtering`: 替换图层的匹配开关语义与替换引用语法。

### Modified Capabilities

（无）

## Impact

- 后端：`backend/loglayer/builtin/replace.py`
- 测试：`tests/unit/test_replace_layer.py`（新增）
- 文档：`README.md`、`frontend/src/components/HelpPanel.tsx`
