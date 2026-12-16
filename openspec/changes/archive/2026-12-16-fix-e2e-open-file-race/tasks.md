# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `useWorkspaceConfig.restore.test.ts`：
  - 恢复读取未返回时用户打开文件，无配置结果返回后文件与激活状态保留；
  - 有保存配置返回时不覆盖用户文件且不调用恢复 openFile；
  - 布局读取未返回时用户打开文件，迟到的布局结果不覆盖状态。
- [x] 1.2 运行目标 vitest 确认失败（红）。

## 2. 实现

- [x] 2.1 `useWorkspaceConfig` 跟踪内部文件更新，检测恢复期间外部文件变更并取消本次恢复；`restoreInFlight` 结束后正确更新 restoreState。
- [x] 2.2 `EditorArea` 文件面板暴露 `data-log-panel-file` / `data-log-panel-state`。
- [x] 2.3 E2E helper 增加 `wait_for_active_file` / `active_log_view` 并更新打开文件与工作区搜索用例等待目标文件 ready。

## 3. 验证与收尾

- [x] 3.1 目标 vitest 先红后绿；全量 `npm test`、`npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build`
- [x] 3.2 目标 E2E 连续多轮通过，记录次数/耗时
- [x] 3.3 后端 `python3 -m pytest -q`、`ruff check backend tests tools`
- [x] 3.4 `openspec-cn validate` 并归档
