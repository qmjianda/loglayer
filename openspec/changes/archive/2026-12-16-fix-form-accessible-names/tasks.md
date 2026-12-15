# Tasks

## 1. 验收测试（先红）

- [x] 1.1 目标测试断言搜索输入、查找输入、快捷键搜索、设置数字输入、预设名称输入可通过 role+name 定位；SearchInput 三个开关有可访问名称。
- [x] 1.2 运行目标测试确认失败（红）。

## 2. 实现

- [x] 2.1 为缺失输入/开关补 aria-label。
- [x] 2.2 保留现有 placeholder/title/交互。

## 3. 验证与收尾

- [x] 3.1 目标 vitest 先红后绿；全量 `npm test` 通过
- [x] 3.2 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build`
- [x] 3.3 `openspec-cn validate form-accessible-names --strict` 并归档
