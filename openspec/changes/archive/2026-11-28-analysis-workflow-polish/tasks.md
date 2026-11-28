# Tasks

按 ATDD 执行：先写对应 pytest/Vitest/Playwright 验收测试并确认失败，再实现到绿。

## 1. 级别快速过滤与过滤条

- [x] 1.1 实现快速等级图层工具函数（切换/多选/清空）并接入 App；Vitest 验证图层创建、叠加、删除和 skipHistory。
- [x] 1.2 InspectorSummary 级别统计改为可点击按钮并暴露选中态；Vitest 验证点击回调。
- [x] 1.3 新增 FilterBar：显示搜索过滤与启用的数据图层，支持移除/选中/清除；Vitest 验证渲染和回调；Playwright 验证点击 ERROR 后行数收敛、chip 移除恢复。

## 2. 工作区搜索

- [x] 2.1 后端新增工作区搜索方法/API（流式 rg、分组、上限、错误），集成测试覆盖跨文件、正则/大小写、截断、目录不存在。
- [x] 2.2 前端新增 WorkspaceSearchPanel + bridge 客户端；Vitest 覆盖成功/空/错误/截断/点击结果。
- [x] 2.3 新增 workspace 侧栏视图、`Ctrl/Cmd+Shift+F` 快捷键与命令；Playwright 验证跨文件搜索并点击结果打开定位。

## 3. 导出与复制

- [x] 3.1 LogExporter 增加内存渲染与可见行收集上限；后端新增 `/api/export_visible_content` 并覆盖 TXT/JSON/CSV 集成测试。
- [x] 3.2 前端导出 helper + 三个命令 + Toast；Playwright 验证下载文件名与过滤后内容。
- [x] 3.3 日志行右键菜单新增“复制整行（含行号）”；Playwright/Vitest 验证剪贴板内容。

## 4. 最近文件、标签徽标与重开

- [x] 4.1 新增 useRecentFiles（localStorage 去重/上限/清理）并接入 onFileLoaded；Vitest 覆盖持久化与去重。
- [x] 4.2 UnifiedPanel 增加最近文件区，支持打开/移除/清空；Vitest 验证渲染与回调。
- [x] 4.3 EditorArea 自定义 tab 显示监视/过滤徽标且保留关闭/拖拽；Playwright 验证徽标出现消失和关闭。
- [x] 4.4 App 关闭栈 + 重开命令 + `Ctrl/Cmd+Alt+T` 快捷键；Vitest/Playwright 验证恢复、去重和无历史 no-op。

## 5. 集成验收

- [x] 5.1 后端 pytest、ruff；前端 tsc/eslint/prettier/vitest/build。
- [x] 5.2 隔离实例跑新增 Playwright 与搜索、分屏、书签、监视、滚动回归。
- [x] 5.3 更新快捷键/帮助/README 文档。
- [x] 5.4 归档变更并提交推送。
