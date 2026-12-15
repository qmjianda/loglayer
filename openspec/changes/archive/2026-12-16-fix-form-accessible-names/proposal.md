# Proposal

## Why

多个输入框只依赖 placeholder 或相邻视觉文本，没有显式可访问名称：查找条、快捷键搜索、搜索面板、图层重命名、设置数字输入、预设名称。读屏用户无法可靠判断输入用途；数字输入框的可见标签也未与 input 关联。

## What Changes

- 为 SearchInput、SearchPanel、EditorFindWidget、KeyboardShortcutsPanel、LayersPanel 重命名、SettingsPanel NumberInput、SavePresetPopover 输入补充 `aria-label`。
- SearchInput 的 Aa/全字/正则开关补充 aria-label（保留 title 提示）。
- 新增/补充组件测试，用 `getByRole(..., { name })` 验证可访问名称。

## Capabilities

### New Capabilities

- `form-accessible-names`: 表单控件的可访问名称覆盖。

### Modified Capabilities

（无）

## Impact

- 前端：上述组件与对应测试文件
