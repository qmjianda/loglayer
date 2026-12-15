# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `frontend/src/hooks/useSettings.test.tsx`：
  - 非法 JSON、数组/字符串/null 载荷 → 全部默认值。
  - 字段类型错误（theme/fontSize/lineHeight/布尔/cacheSizeMB）→ 回退默认。
  - 越界数值按 UI 范围夹取；合法部分设置保留。
  - 非法主题时 resolvedTheme 为 dark。
- [x] 1.2 运行目标测试确认失败（红）。

## 2. 实现

- [x] 2.1 增加 `clampNumber`、`boolSetting` 与主题枚举校验。
- [x] 2.2 `normalizeSettings` 返回完整 `AppSettings`，Provider 直接使用规范化结果。
- [x] 2.3 保持合法旧设置与默认值行为不变。

## 3. 验证与收尾

- [x] 3.1 目标 vitest 先红后绿；全量 `npm test` 通过
- [x] 3.2 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build`
- [x] 3.3 `openspec-cn validate fix-settings-normalization --strict` 并归档，主规范纳入同一 PR
