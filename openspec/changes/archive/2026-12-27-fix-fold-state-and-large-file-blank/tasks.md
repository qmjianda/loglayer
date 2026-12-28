# Tasks

- [x] 1.1 折叠状态保留：`DisplayState::reset_for_plan` 同可见集合保留展开与布局修订号；核心/host 测试与搜索缓存键忽略 `includeHidden`。
- [x] 1.2 大文件稳定：管线/监视布局与匹配计数修订号单调应用（FileLoaded 权威重置）、stale 回读、LogViewer 自动重试与不清空缓存回归测试。
- [x] 1.3 E2E：搜索/查询变化与切换“搜索折叠行”保留展开折叠段；大文件手动/自动化验证切换折叠不白屏。
- [x] 1.4 全量验证：`cargo test --workspace`、`npm test`、`npm run build`、`npm run lint`、`npm run format:check`、`npm run protocol:check`、light E2E。
