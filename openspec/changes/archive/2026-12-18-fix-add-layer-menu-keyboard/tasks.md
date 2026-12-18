# Tasks

## 1. 验收测试（先红）

- [x] 1.1 AddLayerMenu 菜单项 click 激活与 `type="button"` 断言（修复前红）。
- [x] 1.2 菜单打开聚焦首个菜单项、Escape 关闭并阻止冒泡（修复前红）。
- [x] 1.3 InspectorPanel “添加图层”/“新建分组”按钮 click 激活（修复前红）。

## 2. 实现

- [x] 2.1 AddLayerMenu 按钮改 onClick/type=button，聚焦首项并处理 Escape。
- [x] 2.2 InspectorPanel 触发按钮与新建分组按钮改 onClick/type=button。

## 3. 验证

- [x] 3.1 目标 vitest、全量 vitest、全量 pytest、ruff 通过。
- [x] 3.2 tsc、lint、format:check、build 通过。
- [x] 3.3 相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-add-layer-menu-keyboard --strict` 通过并归档。
