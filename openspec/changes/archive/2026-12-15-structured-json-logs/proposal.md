# Proposal

## Why

现代服务大量输出 JSON Lines 日志，而 LogLayer 目前把每一行都当作纯文本：用户无法按字段过滤（如 `level=ERROR`、`context.user.id=42`），字段值只能靠肉眼在整行 JSON 里找，大文件下尤其低效。编码支持（P2）已落地，日志内容能被正确解码，0.2.0 里程碑可以转向结构化日志这一核心分析能力。

## What Changes

- 自动识别 JSON Lines 日志：打开文件时采样判断是否为 JSON 对象行，把结果作为文件元数据暴露给前端；非 JSON 行保持原样显示。
- 新增后端 JSON 字段过滤图层：支持点路径字段（如 `context.user.id`）、运算符（存在、等于、包含、正则、数值比较），与现有 FILTERING 图层一样进入后端管线、参与工作区持久化与预设保存。
- 新增前端结构化渲染器：仅解析当前可见行，对 JSON 的 key/value 做视觉区分并保持虚拟滚动性能；非 JSON 行与旧行为一致。
- 前端提供字段选择/过滤入口：展示采样得到的高频字段路径，点击即可生成字段过滤图层配置，无需手写路径。
- 测试与文档：补充 JSON 检测、字段过滤（含嵌套/非法行/非 JSON 行/编码文件）、渲染器与跨栈 e2e；更新 README 与帮助页说明 JSON Lines 支持范围。

## Capabilities

### New Capabilities

- `structured-json-logs`: 识别 JSON Lines 日志、按字段过滤，并在不牺牲大文件虚拟滚动性能的前提下结构化渲染可见行。

### Modified Capabilities

<!-- 现有图层系统、渲染注册表与持久化机制直接复用，不改变既有能力的需求。 -->

## Impact

- 后端：检测与字段解析模块、`builtin/` 新增 JSON 字段过滤图层并注册、`file_bridge`/`session` 暴露检测元数据、管线 worker 接入过滤层；新增单测与性能护栏。
- 前端：`rendering/` 新增结构化渲染器、字段过滤配置 UI/字段列表、`types.ts`/`bridge_client.ts`/`useFileManagement.ts` 合并检测元数据；新增 vitest 与 e2e。
- 兼容性：纯文本日志检测为 false，既有行为与性能路径不变；非 UTF-8 文件先在解码后的文本上解析，复用既有编码能力。
- 非目标：不做完整 JSONPath/查询语言，不索引字段倒排，不做跨文件聚合分析。
