# Tasks

## 1. 验收测试与基线（先红）

- [x] 1.1 记录修复前 100k 行 LEVEL 渲染基准耗时（188.7ms / 220.7ms / 227.8ms 三次）。
- [x] 1.2 新增测试：`getLevelMatcher` 同级别复用同一 RegExp、不同级别不同实例、跨行渲染结果稳定且 lastIndex 重置；自定义 levels 仅匹配配置级别、非法 levels 回退默认；HIGHLIGHT wholeWord 中段区间不含前导分隔符。确认失败（红）。

## 2. 实现

- [x] 2.1 `registry.ts` 导出 `getLevelMatcher`（64 上限有界缓存、字面量转义）；LEVEL 渲染器使用缓存正则 `exec` 循环，直接取匹配区间。
- [x] 2.2 非数组/含非字符串 levels 安全回退/跳过；保留默认配色与匹配顺序；修正 `matchedSpan` 整词偏移。

## 3. 验证与收尾

- [x] 3.1 目标测试转绿；优化后 100k 行基准 74.3~76.1ms（约 2.6~3x）
- [x] 3.2 `npm test` 全量、`npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build`、`ruff check backend tests tools`
- [x] 3.3 `openspec-cn validate perf-level-renderer-matcher-cache --strict` 并归档
