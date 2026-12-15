# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `layerValidation.test.ts`：默认/毫秒/时区格式合法；`%Q`、末尾 `%` 非法；显式空格式提示未填写；pattern 缺失时不误报。
- [x] 1.2 运行目标测试确认失败（红）。

## 2. 实现

- [x] 2.1 增加 strptime 指令白名单与扫描函数。
- [x] 2.2 `TIME_RANGE` 分支在 pattern 存在时校验 format。

## 3. 验证与收尾

- [x] 3.1 目标 vitest 先红后绿；全量 `npm test` 通过
- [x] 3.2 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build`
- [x] 3.3 `openspec-cn validate fix-time-layer-format-validation --strict` 并归档，主规范纳入同一 PR
