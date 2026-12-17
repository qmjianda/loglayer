# Design

## Context

`useUIState` 在 window 上监听快捷键，并计算 `isInput = INPUT/TEXTAREA/contentEditable`。Ctrl+B/O/H 使用了 `!isInput`，但 Ctrl+Z/Y/G 与 F2 漏加守卫；`useCommands` 已有 `isInputTarget` 早返回守卫，无需改动。

## Decisions

- Ctrl/Cmd+Z/Y：`if (isCmdOrCtrl && (isZ || isY) && !isInput)`；输入控件的原生文本撤销/重做与浏览器行为保持不被 preventDefault 拦截。
- Ctrl/Cmd+G 与 F2：同样加 `!isInput`，非输入态行为不变。
- Ctrl+F 保持注释声明的例外（任何焦点都聚焦 find widget）。
- 测试使用真实 `<input>` 作为事件 target 并 `bubbles: true` 派发到 window，避免仅测 window target 漏掉 isInput 分支。

## Non-Goals

- 不改变 Escape 两段式行为及 find widget 自身的 stopPropagation 逻辑。
- 不改 useCommands 的快捷键定义。
