# Tasks

## 1. 验收测试（先红）

- [x] 1.1 ErrorBoundary 空错误消息中文兜底 + 重试按钮 type/cursor-pointer。
- [x] 1.2 InputMapper 未知字段类型中文提示。
- [x] 1.3 LogViewer 非空加载态中文文案。
- [x] 1.4 Button 加载态中文文案 + cursor-pointer。
- [x] 1.5 ContextMenu 中文菜单项（添加/移除书签）。
- [x] 1.6 运行目标测试确认先红。

## 2. 实现

- [x] 2.1 替换上述组件英文文案并补齐按钮属性/样式。
- [x] 2.2 同步更新 `log-viewer-rendering` 规范与新增 `ui-copy-consistency` 规范。

## 3. 验证

- [x] 3.1 目标 vitest、tsc、lint、format:check、build 全绿。
- [x] 3.2 全量 vitest、pytest、ruff 全绿。
- [x] 3.3 相关 e2e（分析工作流/快捷键菜单）通过。
- [x] 3.4 `openspec-cn validate fix-ui-chinese-copy --strict` 通过并归档。
