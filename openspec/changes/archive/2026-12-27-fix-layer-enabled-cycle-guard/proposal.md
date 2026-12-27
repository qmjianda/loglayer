# Proposal

## Why

后端 `parse_layers`（轮 47）已对祖先链循环/深度 >64 做有效启用防护，但前端 `utils/layerEnabled.ts::isLayerEffectivelyEnabled` 仍无环检测递归：

- 持久化/导入的脏图层数据若存在文件夹 `groupId` 相互引用（`a -> b -> a`）或自引用，`LayersPanel`/`FilterBar`/渲染层计划调用时触发 `RangeError: Maximum call stack size exceeded`，整页崩溃；
- 违反旧 Python `layer_state` 成环脏数据视为无效的既有语义与 `layer-interaction` 文件夹级联一致性。

先红：`layerEnabled.test.ts` 中循环/自引用用例抛 `RangeError: Maximum call stack size exceeded`。

## What Changes

- `isLayerEffectivelyEnabled` 改为迭代向上遍历：使用 `Set<LogLayer>` 检测环、深度计数 `>64`（与后端一致）直接返回 `false`；保留自身/祖先禁用、系统托管、孤儿父节点按自身 enabled 的语义。
- 测试补充两节点循环与自引用循环断言不抛错且返回 `false`。

## Capabilities

### Modified Capabilities

- `layer-interaction`：前端文件夹祖先链成环/超深脏数据不得栈溢出，按无效启用处理。

## Impact

- 前端：`frontend/src/utils/layerEnabled.ts`、`frontend/src/utils/layerEnabled.test.ts`
- 后端/协议无变化、不改版本号。
