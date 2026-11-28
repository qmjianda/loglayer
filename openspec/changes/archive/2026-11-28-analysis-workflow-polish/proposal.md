## Why

LogLayer 已经具备完整的大文件浏览、搜索、图层、书签、监视和分屏能力，但真实排障时仍有几个高频动作没有闭环：只能搜当前文件、级别统计不可操作、过滤结果无法导出、关闭标签后无法恢复、最近打开的文件没有全局入口。下一步应围绕“分析工作流”补齐这些日常动作，而不是继续增加零散 UI。

## What Changes

- 级别统计可点击：点击 ERROR/WARN 等统计切换快速等级过滤，支持多选和清除；编辑器上方显示当前搜索/图层过滤条件汇总条。
- 工作区搜索：后端用 ripgrep 搜索整个工作区并分组返回文件/行；前端新增工作区搜索视图，支持正则/大小写/全字，点击结果打开文件并定位。
- 导出与复制：把当前过滤后的可见日志导出为 TXT/JSON/CSV（浏览器下载）；新增复制整行含物理行号。
- 最近文件：全局持久化最近打开的日志文件，支持重新打开、单元格移除和清空。
- 标签导航：tab 显示监视/过滤/搜索状态徽标；支持重新打开最近关闭的标签页。
- 更新快捷键面板、命令面板与应用内帮助。

## Capabilities

### New Capabilities

- `level-quick-filters`: 可点击级别统计、快速等级过滤与当前筛选条件汇总。
- `workspace-search`: 跨文件的工作区搜索与结果导航。
- `export-visible-view`: 当前过滤视图导出与带行号复制。
- `recent-and-tab-navigation`: 最近文件、标签状态徽标与重开关闭标签。

## Impact

- 后端：`backend/bridge/file_bridge.py`（工作区搜索）、`backend/loglayer/export.py`（内存导出）、`backend/main.py`（新接口）。
- 前端：`InspectorSummary`/`InspectorPanel`/`InspectorDock`、`Sidebar`/`SidebarView`/`UnifiedPanel`、`EditorArea`/新 tab 组件、`LogViewer`、`App`、`useCommands`、`useUIState`、`shortcuts`、`bridge_client`、新增 `WorkspaceSearchPanel`/`FilterBar`/`useRecentFiles`。
- 测试：后端工作区搜索与导出集成测试、前端 hook/组件 Vitest、工作区搜索/等级过滤/导出/标签/最近文件 Playwright。
- 复用现有依赖：ripgrep、react-virtuoso、lucide-react、sonner；不新增运行时依赖。
