# Proposal

## Why

工作区搜索虽然已经可用，但状态随侧栏视图切换丢失、点击结果只跳转不高亮命中词，非法正则还会被静默显示成“没有找到匹配”。同时后端有 5 处手工拼接 ripgrep 命令，参数顺序和退出码处理不一致：字面查询以 `-` 开头时会被 rg 当成选项（`-ERROR` 直接报错、`-error` 静默匹配错误内容），部分管线错误被吞掉。顶部“搜索命令”入口又因左右控件宽度不等而视觉偏移。这些问题集中暴露了搜索链路的正确性与可维护性缺口，需要一次性收敛。

## What Changes

- 顶部命令入口改为三列布局，使“搜索命令…”在标题栏可用宽度内真正水平居中。
- 工作区搜索状态（词、配置、结果、错误）移入 store，切换侧栏视图或打开帮助后返回仍保留；打开帮助不再清空侧栏当前视图。
- 点击工作区搜索结果时，把搜索词与配置写入目标文件面板的 per-tab 搜索状态，跳转后命中词和当前行均高亮，并可直接继续 F3 导航。
- 工作区搜索改用 `rg --json` 解析，非法正则/权限错误等退出码 2 会返回可读错误，而不是空结果。
- 新增统一 ripgrep 命令构造模块：所有 rg 调用统一“开关在前、`-e <pattern>` 显式指定模式、`--` 分隔目标”，字面词以 `-` 开头也按原文处理；统一检查退出码，非 0/1 不再静默。
- 覆盖单文件搜索、工作区搜索、过滤管线、统计 worker 与内置图层参数，删除重复的命令拼接。
- 增加后端单测、前端组件测试与 e2e 验收：居中、状态保持、跳转高亮、非法正则、前导 `-` 查询。

## Capabilities

### New Capabilities

无。

### Modified Capabilities

- `workspace-search`: 工作区搜索视图状态跨视图保持；点击结果后目标行与命中词高亮；非法正则返回错误而非空结果；后端使用结构化输出解析。
- `search-query-correctness`: 所有 ripgrep 调用统一命令构造与错误上报；字面查询以 `-` 开头不被解析为选项；工作区/管线/统计错误不再静默。
- `app-shell-controls`: 顶部命令入口水平居中；帮助文档作为主内容视图，不覆盖或卸载侧栏当前视图。

## Impact

- 前端：`frontend/src/App.tsx`、`components/layout/SidebarView.tsx`、`components/WorkspaceSearchPanel.tsx`、`hooks/useUIState.ts`、新增 `store/workspaceSearchStore.ts`。
- 后端：新增 `backend/loglayer/rg_command.py`，修改 `backend/bridge/search_matching.py`、`file_bridge.py`、`workers.py`、`loglayer/builtin/filter.py`、`loglayer/builtin/level.py`。
- 测试：`tests/unit/`、`tests/integration/test_workspace_search.py`、`frontend/src/**/*.test.tsx`、`tests/e2e/test_analysis_workflow.py`。
- API：REST 端点与请求结构不变；工作区搜索错误响应从静默空结果改为带 `error` 字段。
- 依赖：不新增第三方依赖，继续使用自带 ripgrep 二进制。
