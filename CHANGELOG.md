# Changelog

本仓库采用 Conventional Commits 风格提交前缀（Feat:/Fix:/Perf:/Refactor:/Docs: 等）。
首发版本说明按当前可发布能力整理；后续版本可使用 git-cliff 生成，版本号与
package.json / backend/loglayer/__init__.py 手工同步。

## [0.3.0] - 2026-12-16

### 🚀 Features

- JSON 字段采样高频候选值并支持一键 equals 过滤
- 图层配置校验提示（图层行警告与配置面板提示）
- 相对时间过滤支持最新日志时间锚点
- WebSocket 重连后自动恢复后端缺失的文件会话
- 分层规模性能护栏与 heavy e2e 独立入口

### 🐛 Bug Fixes

- 修正范围图层物理行号与等级图层整词语义
- 时间过滤支持时区/毫秒并统一前端边界校验
- JSON 字段路径支持字面点号键并统一前后端解析
- JSON 数值 equals 统一按数值语义比较
- 索引与派生缓存绑定文件快照，避免追加后命中旧偏移
- SQLite 存储损坏时隔离并自动重建
- 书签索引与注释校验，忽略越界脏数据
- 过滤条按 registry 分类覆盖插件过滤/转换图层
- 自定义时间正则无捕获组时不再崩溃并统一索引语义
- 自定义时间图层格式指令校验
- 应用设置读取逐字段规范化，脏数据回退默认值
- 仅对 SQLite 损坏错误隔离，锁定/权限错误保留原库
- 正则校验按执行引擎区分，后端语法不再误报
- 过滤条补全范围与替换图层摘要
- 最近文件读取过滤脏数据并按路径去重
- 工作区恢复图层去重并清理无效父子关系
- 应用预设时跳过未知类型与系统托管图层
- 表单输入补充可访问名称
- 相对时间过滤非法配置保持 no-op
- 相对时间 exclude_older 开关正确控制旧行
- 文件激活与 dockview 就绪解耦，避免搜索/最近文件打不开
- 工作区恢复期间保留用户文件操作并加固 E2E 确定性等待
- 转换层管线生命周期与 native 过滤顺序执行

### 🧪 Testing

- 补齐重连恢复相关覆盖率

### Release checks

- Backend: 540 pytest tests passed.
- Frontend: 90 test files / 521 tests passed.
- e2e: light suite CI green; heavy 1.3GB local 5 passed in 61s.
- Changed-line coverage: CI gate passed (70% threshold); reconnect recovery change reached 96%.
- Local wheel build + clean install + browser smoke passed (`loglayer-0.3.0-py3-none-manylinux_2_17_x86_64.whl`).

## [0.2.0] - 2026-12-15

### 🚀 Features

- 支持日志文件编码自动检测与手动切换
- 支持 JSON Lines 结构化日志与字段过滤
- 新增 JSON 字段高亮图层
- JSON 字段入口支持一键生成高亮图层

### 🐛 Bug Fixes

- 避免远程路径选择器旧请求覆盖新目录
- E2e 分屏测试不再依赖 gitignored 日志
- 稳定 e2e 二次打开行数断言
- 工作区搜索 e2e 限定日志视图避免严格模式冲突
- 修正替换图层搜索开关与 $1 捕获引用语义
- 行背景图层按 opacity 输出半透明背景
- 顶部过滤条覆盖 JSON 字段与时间过滤图层
- 时间过滤图层默认不限边界并让 time_format 生效
- 隐藏系统托管书签图层入口并补齐内置图层图标

### 💼 Other

- 升级运行时矩阵并接入 e2e CI
- 加固编码 e2e/性能护栏并固化里程碑发版流程
- 归档 post-encoding-hardening 变更

### 📚 Documentation

- 归档 post-014-hardening 变更
- 提案结构化 JSON Lines 日志支持（0.2.0 主题）
- 归档 structured-json-logs 变更并生成主规范

### ⚡ Performance

- LEVEL 渲染器复用级别匹配正则并修正整词区间

### 🧪 Testing

- 补充编码切换前端测试并抽离切换逻辑

### Release checks

- Backend: 470 pytest tests passed.
- Frontend: 84 test files / 462 tests passed.
- e2e: 60 passed; TypeScript, ESLint, Prettier, Ruff and production build passed.
- Changed-line coverage: CI gate passed (70% threshold).
- Local wheel build + clean install + browser smoke passed (`loglayer-0.2.0-py3-none-manylinux_2_17_x86_64.whl`).

## [0.1.4] - 2026-12-14

### 🐛 Bug Fixes

- 统一搜索历史持久化格式并迁移旧数据
- 加固持久化读取边界与根级错误隔离
- 移除已删除 company 流程的残留验收测试
- E2e 预检阻止跨平台 backend 假失败
- FileLoaded 信号副作用移出状态更新器
- 重新打开文件的 fileLoaded 不再被关闭守卫丢弃
- 适配 dockview 8 面板切换时序

### 💼 Other

- 移除未使用技能与旧公司流程文档
- 引入季度清理技能并修正文档漂移
- 扩展 CI 运行时矩阵至 Python 3.12 / Node 22
- 增加确定性性能护栏并接入 CI
- 锁定 Python 依赖约束
- 升级核心前端依赖大版本
- 增加改动行覆盖率门槛

### 🚜 Refactor

- 统一行内容读取并加固导出一致性
- 统一 ripgrep 子进程生命周期
- 统一行窗口合并与裁剪
- 拆分 PipelineWorker 编排
- 加固 bridge_client 传输错误契约
- 抽出 LevelStatsService 并改用图层统计能力
- 拆分 LogViewer 几何/滚动/浮层
- 拆分 InspectorPanel 菜单与折叠区

### 📚 Documentation

- 修正索引与 e2e 生命周期描述

### ⚡ Performance

- 时间范围过滤引入时间索引与预过滤
- 前端测试按 CPU 提升并发
- 缓存 LogRow 图层计划与匹配正则
- 时间索引追加时复用前缀块
### Release checks

- Backend: 326 pytest tests passed.
- Frontend: 78 test files / 406 tests passed.
- e2e: 58 passed; TypeScript, ESLint, Prettier, Ruff and production build passed.
- Changed-line coverage: 79% (70% gate).

## [0.1.3] - 2026-12-12

### Added

- 新增 CentOS 7 / 内网离线包：独立 Python 3.12（glibc 2.17）+ 全部依赖 wheelhouse + 静态 musl rg，目标机无需系统 Python、pip 或网络。
- 离线包附带 SHA256 校验文件；CI 增加 manylinux2014 容器启动验证，release workflow 自动构建并附到 GitHub Release。

### Fixed

- 添加/移除过滤图层时过滤汇总条保持固定高度，标签栏与日志视图不再纵向跳动。
- 多标签场景下非激活标签的关闭按钮保持可见。
- 大文件过滤后，晚到的旧行拉取响应不再覆盖最新过滤结果。

## [0.1.2] - 2026-12-12

### Changed

- 发布平台专用 wheel：`win_amd64` 与 `manylinux_2_17_x86_64`（CentOS 7 兼容）。
- Linux wheel 内置静态 musl rg，Windows wheel 内置 rg.exe；不再发布 `py3-none-any` 通用 wheel。
- 构建脚本按当前平台准备资源；Linux wheel 自动重打 manylinux_2_17 标签。
- CI 增加 Windows wheel 构建/冒烟，以及 manylinux2014 容器兼容性验证。
- 暂不发布 sdist；源码安装使用 GitHub 仓库。

## [0.1.1] - 2026-12-12

### Fixed

- 修复生产构建中 React/use-sync-external-store 的 vendor 循环依赖导致的首屏黑屏
  （`Cannot read properties of undefined (reading 'forwardRef')`）。
- 增加生产 bundle 的真实浏览器冒烟测试；补充 favicon，消除 `/favicon.ico` 404。

## [0.1.0] - 2026-11-07

首个公开版本。当前产品形态为本地 FastAPI 服务 + 浏览器前端，不包含内嵌桌面壳。

### Features

- 大文件行偏移索引与虚拟化日志查看。
- 基于 ripgrep 的当前文件搜索：文本、正则、大小写和全字匹配。
- 高亮/过滤两种搜索模式，以及搜索历史和匹配导航。
- 过滤、等级、范围、时间、相对时间、替换、高亮、行背景和书签图层。
- 书签备注、F2/Shift+F2 导航、JSON 导出和工作区持久化。
- 本地文件监视提示、诊断浮层、FastAPI `/docs` 和 WebSocket `/ws`。
- Docker、PyPI wheel 与源码运行方式。

### Release checks

- Backend: 219 pytest tests passed.
- Frontend: 35 test files / 201 tests passed.
- TypeScript build, ESLint, Prettier, Ruff and e2e environment checks passed.
- Production frontend uses React/vendor code splitting for smaller initial application chunks.

### Known limitations

- 当前版本按 UTF-8 解码日志；非 UTF-8 文件可能出现替换字符。
- 文件监视检测变化但不会自动重新索引追加内容。
- PyInstaller 独立程序需要分别在 Windows 和 Linux 上构建。

## Pre-release development history

以下内容是首个公开版本之前的开发记录，不代表每项能力都仍作为当前用户功能提供。

### 🚀 Features

- Implement UnifiedPanel, update styling with TailwindCSS, and refactor log processors
- Unified backend-first architecture with multi-session support and bug fixes
- Add file loading skeleton UI and remove default layer preset
- Optimized startup handshake, added premium app icon, and polished UI/UX
- Refactor Explorer UI and enhance FileTree functionality
- 优化已打开文件和图层面板UI交互
- Implement workspace session persistence and update user manual
- Add Qt compatibility layer, support PyInstaller standalone EXE, and fix session restoration bugs
- Implement unified python-driven layer system and robust drag-and-drop hierarchy management
- Add TimeRange layer and fix UI expansion logic
- Implement Nearest Next search navigation and fix UI search issues
- Layer decoupling architecture - Processing vs Rendering layers
- Implement bookmark enhancements and system-managed layer architecture
- Implement custom context menu in LogViewer
- *(bookmark)* Enhance bookmark functionality
- Deep integrate bookmarks into layer system and fix UX issues
- 完善设置系统、命令面板和响应式布局
- 完善主题系统和组件架构统一
- 实现 OpenSpec change - 主题完善和性能监控
- 集成性能监控到 StatusBar
- 完成 OpenSpec change - 主题、性能监控和搜索
- 完成主题系统、过渡动画和可访问性优化
- 实现 AI 助手功能 - 时间戳检测、时间范围建议、聊天面板
- 实现SQL查询解析器、JSON树视图、日志统计面板基础组件
- 添加统计面板到侧边栏视图
- 添加文件监视功能和API
- 集成文件监视功能到App
- 文件监视自动滚动到新内容
- 添加日志统计计算hook
- LogViewer 右键菜单添加 JSON 展开功能
- StatusBar 添加文件监视状态指示器
- LogViewer 添加新内容提示按钮
- Add real AI connection test and OpenAI custom URL support
- Add real log level statistics with backend calculation
- Add --host parameter for external access
- VFS-SQLite 索引缓存 + LRU 淘汰 + wasOpen 历史持久化
- LogViewer DOM 虚拟化重构 + 工作区持久化 + 分屏滚动位置保持

### 🐛 Bug Fixes

- Highlight layer stacking and stats synchronization
- Stop drag event propagation to fix DND UI
- Browser mode file dialogs and frontend cleanup
- Ripgrep hyphen query bug and update project map
- Packaging bugs and remove build/ from tracking
- *(bridge)* Preserve system-managed layers during sync
- Improve search navigation and counter (Ctrl+F)
- LogViewer selection rendering, Ctrl+F auto-fill, and bookmark preview loading
- 修复书签和菜单Bug
- 使用React Portal修复鼠标穿透问题
- 修复LogViewer滚动性能问题
- 修复虚拟滚动时底部出现空白背景的问题
- 优化 LogViewer 预加载 buffer，提升快速滚动体验
- 修复快速滚动时黑色闪屏问题，统一容器和canvas背景色
- 统一主题配色，将 bg-dark-2 替换为 bg-theme-base/bg-theme-surface
- 添加 Windows 到 Linux 路径转换逻辑，解决跨平台文件打开问题
- Platform-aware path conversion for Windows/Linux compatibility
- Use Path for cross-platform path resolution
- Move Perf button away from StatusBar and prevent bookmark trigger
- Handle partial indexing correctly in frontend
- Use file path instead of mmap for multiprocessing (pickle error)
- Use camelCase lineCount for frontend compatibility
- Address critical bugs from deep analysis report
- 书签锚定物理行号 + 双行号 gutter（修复过滤视图下书签跳转错位）

### 💼 Other

- Reorganize project structure and consolidate logs
- Use simple efficient single-threaded indexing

### 🚜 Refactor

- Cleanup unused processors and optimize backend imports
- Extract search and bookmark logic to mixins and hooks, optimize LogViewer performance, and fix regressions
- Unify refresh logic, implement layered caching, split SearchMixin
- Unify skills to .agents directory, remove duplicates
- Remove PyQt6 dependencies, migrate tests to threading
- 提取公共工具函数，删除未使用组件
- 完善主题系统，添加更多 CSS 变量
- 替换更多硬编码颜色为主题变量
- 替换 EditorGoToLineWidget 硬编码颜色
- 替换 CommandPalette, KeyboardShortcutsPanel 硬编码颜色
- 替换 SearchPanel 硬编码颜色为主题变量
- 替换 EditorFindWidget 硬编码颜色
- 替换 BookmarkPopover 硬编码颜色
- 完善主题变量替换，添加 requests 依赖
- 完善AI配置界面，修复API URL问题，添加AI侧边栏视图
- 重构主题系统，建立统一的配色架构
- Frontend architecture optimization
- Docs-restructure — AGENTS.md 为唯一会话入口，移除状态文档，归档 opsx 变更

### 📚 Documentation

- 完善代码中文注释并新增开发者学习指南 (LEARNING_PATH)
- Update PROJECT_MAP.md with Phase 5 optimization details
- 更新 PROGRESS.md 记录新功能

### ⚡ Performance

- Optimize indexing and pipeline; fix loading hang
- Lazy indexing for instant file display
- Multi-process parallel indexing for large files
- Add fast preview mode for instant content display

### 🧪 Testing

- Consolidate backend core tests and cleanup temporary scripts
- Complete Phase 6 Automated Testing Enhancement with pytest suite

### ⚙️ Miscellaneous Tasks

- Ignore python bytecode files and cleanup index
- Archive state before optimization (2026-02-07)
- 创建 OpenSpec change - add-log-analysis-features
- 更新任务进度
- 更新任务进度
- 归档 OpenSpec change - add-log-analysis-features
