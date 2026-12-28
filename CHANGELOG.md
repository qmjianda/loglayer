# Changelog

本仓库采用 Conventional Commits 风格提交前缀（Feat:/Fix:/Perf:/Refactor:/Docs: 等）。
首发版本说明按当前可发布能力整理；后续版本可使用 git-cliff 生成，版本号与
package.json / Cargo.toml / AGENTS 版本信息通过 `python3 tools/release.py` 同步。

## [Unreleased]

## [0.5.2] - 2026-12-29

### 🚀 Features

- 增加平台 wheel 内置原生二进制的 pip 分发（Linux musl manylinux_2_17_x86_64 / Windows win_amd64，零依赖启动器）

### 🐛 Bug Fixes

- pip 启动器最低支持 Python 3.6，兼容 CentOS 7 等老系统
- 限制 Docker 与 PyPI 发布触发条件：tag 默认只发布 GitHub Release 与 Docker，PyPI 仅在用户明确同意后手动发布

## [0.5.1] - 2026-12-28

### 🚀 Features

- 引入 Rust 原生日志引擎与本地宿主（保留现有 UI 交互）
- 原生宿主支持静态资源/CLI 参数并补充内核基准
- 流式窗口导出与进度事件，补齐取消/并发提交测试
- 类型化 RPC 协议定义与 ts-rs 类型生成
- 单写者 WorkspaceHost 与类型化 WS RPC，前端客户端/状态投影基础
- 前端切换类型化 RPC 桥接并接入快照事件投影
- 工作区文档 schema/备份回退与损坏条目隔离
- 诊断阶段耗时与缓存来源统计，并发快照稳定测试
- 核心内存源/cutoff/内容锚点与证据摘录，书签锚点持久化
- 核心渲染规则求值与主题无关 style_token，仅计算可见行
- 前端书签读取内容锚点并展示悬空提示
- 可配置引擎并行预算并接入前端并发设置控件
- 引擎渲染段 style_token 接入 RPC 与前端行渲染
- SourceProvider/ViewPlan 与语义对拍 harness
- 性能门禁与统一验证脚本，CI/nightly 接入
- 合并主线 0.5.0 并移植非法日志转换/只读降级到原生宿主
- 过滤隐藏行折叠展开与折叠搜索控制

### 🐛 Bug Fixes

- 悬空书签徽标字号满足 11px 排版契约
- 打开大文件首次同步遇 not_found 静默重试；全量 light/heavy E2E 通过
- 修复大文件滚动裁切/过滚并改用 44px 最小滑块自绘滚动条
- 无标记时隐藏空 Overview Ruler 避免与滚动条并列为两条进度条
- 修复右侧操作台书签 E2E 乐观更新与服务端落定竞态
- 修复 Python 移除后 CI pip 缓存与 Windows 映射单测
- 校验与非法日志转换改为分块流式读取避免整文件入内存
- 级别统计按最高优先级计数并按源版本缓存避免持锁重扫
- 监视增量追加前校验旧前缀指纹并识别同 inode 重写
- 拆分只读模式门禁与执行路由分类并阻断导出写文件
- 工作区搜索对 gz 日志先解压再匹配解压内容
- 非法字节最长连续跨度按相邻偏移累计
- 转换操作表有界裁剪并清理受管目录陈旧残留
- 派生输出校验跨块多字节字符哈希不重复计入
- Gzip 解压支持串联多成员完整解码
- 可见行窗口与搜索匹配范围请求加有界上限
- 工作区只读接口不再写盘或切换当前工作区
- 相对时间过滤非法配置 no-op 与 exclude_older=false 保留全部行
- Time_format 严格限定 iso/standard/unix 时间戳解析模式
- TRANSFORM 按图层顺序参与过滤并统一搜索开关与捕获引用
- 时间解析时区后缀检测避免非 ASCII 输入切片 panic
- 宿主 RPC 路径统一展开 ~ 并保证校验与执行一致
- 行内容读取统一清理 CRLF、渲染/导出截断与 200 字节预览
- 书签越界条目读取隐藏与空文件/越界写入校验
- Gzip 校验/编码/索引失败清理解压缓存
- 整词匹配统一 Unicode 词边界与多编码解码语义
- CLI 位置参数与 Ready 执行允许根目录白名单校验
- Gzip 打开失败不再遗留空 .loglayer 目录
- 打开中的文件可被关闭/重开取消且迟到打开不提交
- JSON_FIELD 字段路径与数值 equals 输入统一 trim
- 前端整词渲染使用 Unicode 词字符边界
- 持久化监视 unavailable 状态并在文件恢复后自动恢复 ready
- CJK 编码检测按脚本特征区分并识别 GB18030 四字节
- 锚点重定位后的书签注释/切换/导航按解析行命中
- 监视未变化快速路径比较文件身份，检测同大小同 mtime 替换
- LEVEL/TIME_RANGE 缺失配置键遵循 schema 默认值
- Windows 文件监视与转换快照使用卷序列号/文件索引身份
- Windows 文件身份改用稳定的 creation_time 属性
- 空白显示展开 tab 后高亮段坐标映射对齐
- 文件监视状态变化事件去重并为快速路径恢复补发事件
- 快速时间戳提取支持多空白与未锚定数字前缀
- 重叠高亮段按后段优先合并为连续非重叠分段
- 非法日志转换流式读取时校验前缀哈希防止并发改写
- 非 UTF-8 日志书签锚点按原始字节与上下文重定位
- 编码切换复用请求取消令牌并在提交前校验取消
- TRANSFORM 整词替换使用统一 Unicode 词边界
- 访问 URL 令牌查询值进行百分号编码
- 后端过滤管线按祖先链有效启用并排除系统托管图层
- UTF-16 行分隔符按码元对齐避免跨码元伪换行
- 监视刷新开始时发布 updating 状态并在失败时恢复
- 自定义时间范围格式严格匹配且边界全有或全无
- 发布图层统计事件驱动计数徽章与 Overview Ruler
- 统计事件测试辅助函数保持跨平台可见性
- 工作区搜索非法正则返回可读中文错误语义
- 自定义 unix/%s 时间格式支持小数秒
- --port 0 输出并使用系统分配的实际监听端口
- 访问 URL 令牌查询参数置于 fragment 之前
- 图层统计快照整体替换避免残留已移除图层分布
- IPv6 主机监听与访问地址使用方括号字面量
- 文件打开发布 indexing 进度事件并在失败时清理
- 搜索过滤模式匹配集收敛到可见行集合
- 前端图层有效启用增加循环与深度防护
- 工作区持久化失败回滚内存文档
- 前端 WebSocket 令牌置于 fragment 之前
- 级别统计并发请求单飞去重
- 清缓存等待在途级别统计扫描
- TIME_RANGE 自定义 %f 遵循 Python 微秒语义
- 访问令牌解析裁剪空白并保持 CLI 优先
- Unix 时间戳按数值阈值区分秒与毫秒
- 恢复书签非字符串注释归一为空串
- 空行锚点按上下文重定位避免空切片误判精确
- 最近使用色读取小写去重并截断 8 色
- 书签旧存储键行号操作不再误中重定位书签
- RPC 建连超时后继续自动重连
- 自动时间戳快速解析遵循内置格式优先级
- 搜索配置变化与匹配总数收缩重置当前匹配
- 相对时间越界配置安全 no-op 避免 chrono panic
- 侧栏搜索框仅拦截已定义 Alt 快捷键
- 多文件批量新增全部发起打开并进入 loading
- 工作区根路径归一化避免等价路径缓存分裂
- 远程路径选择器家目录与 Windows 盘符面包屑归一
- 监视快速路径比较 ctime 检测同 mtime 原地改写
- Gzip 解压区分写入 I/O 失败与损坏数据
- 整词正则匹配支持同起点替代分支回退
- 查找框正则校验对齐后端 Rust 引擎
- 工作区搜索截断标记仅在实际超出上限时置位
- 侧栏搜索框正则校验对齐后端 Rust 引擎
- RPC 建连等待期间支持 abort 立即取消
- 核心可见行渲染遵循统一 CRLF 与截断契约
- 防止导出覆盖打开日志源文件并统一导出行数上限
- Gzip 解压缓存按源内容与身份失效
- 导出前后校验源文件快照基线防陈旧/混合输出
- 导出拒写任一已打开会话源文件防 SIGBUS 与数据丢失
- 非 Radix 浮层统一 Escape 关闭与焦点归还
- 跨平台路径身份比较与相对路径存储按平台语义
- RPC 数值边界请求钳制并防缓存配置溢出崩溃
- 编码/监视任务取消与栅栏失败释放会话状态
- 时间偏移与数值边界校验前后端一致
- 小文件同 inode 重写按 rewrite 归类并重置新增行数
- 受管缓存与回退临时目录防符号链接逃逸并私有化
- 监视不可访问恢复时校验内容指纹避免返回陈旧快照
- CRLF 行尾 CR 不再阻断搜索过滤统计与工作区搜索
- 逐行解码不再二次剥离行首 BOM 字符
- 工作区搜索零上限与文件枚举截断信号贯穿前后端
- 过滤视图下行号坐标与跳转行物理行号换算
- 图层数值配置统一拒绝非有限阈值
- 白名单路径判定解析悬空与最终分量符号链接
- 工作区搜索匹配行内容统一 10000 字节截断契约
- 折叠展开状态保留与大文件布局恢复并隔离时间摘要缓存版本
- 热路径读取校验源基线并拒绝刷新前混合视图
- 宽松正则本地高亮与渲染层校验统一兼容
- 受管目录叶节点拒绝预置符号链接越界读写
- 严格解析 CLI 参数并兼容等号写法
- 缓存条目开销核算与 LRU 淘汰语义对齐
- 非法日志转换对话框异步结果与关闭栅栏
- JSON 树嵌套节点键盘冒泡与路径选择器迟到响应失效
- 诊断浮层补齐缓存/面板/事件覆盖并加刷新栅栏
- 日志右键菜单行操作以已解析物理行为前提并加固书签索引防线
- CRLF 书签行锚点遵循统一行内容语义并支持跨换行符归一化重定位
- 补齐弹出菜单焦点归还与悬停操作键盘可见性并清理书签缓存
- 工作区文档内存缓存改为有界 LRU 防止长期累积
- 视图计划与书签操作接入源基线栅栏防止刷新前混合结果
- 添加图层菜单补齐 ARIA 语义与方向键 roving 聚焦
- E2E 添加图层菜单项按 menuitem 角色定位
- 文件快照接入源基线栅栏并防止陈旧书签跨版本解析
- 高亮色板子菜单支持 ArrowRight/Left 层次化键盘开合
- 日志视图 Ctrl+Enter 读取最新显示行映射避免监听时序竞态
- 索引坐标与折叠显示命令接入源基线栅栏
- 主题对比度令牌收敛与可访问性守卫

### 🚜 Refactor

- 移除旧 Python 后端与 ripgrep 依赖，切换 Rust 单二进制分发
- 集中请求新鲜度协调并移除前端保存哈希
- 移除旧 REST/WS 兼容路由与 plan_service（任务 6.2）

### 📚 Documentation

- 更新原生引擎架构、图层开发指南、非法日志转换与质量巡检相关文档

### ⚡ Performance

- 位图结果/内存 LRU 缓存与增量 watch 版本栅栏
- 字面量整块搜索与块级时间摘要，1.3GB 热点预算达标
- 打开前校验改用只读映射与 ASCII 单趟向量化统计
- 缓存相对时间最新时间戳并允许 anchor=latest 复用计划缓存
- 纯追加监视刷新保留并增量扩展块时间摘要缓存
- 计划缓存键规范化为功能字段并忽略 UI 元数据
- 计划缓存键排除纯渲染层并立即应用新渲染配置

### 🧪 Testing

- 补齐关闭立即重开与快速开关文件生命周期回归
- 同 inode 原地重写用例仅 Unix 运行（Windows 映射限制）
- 补充行坐标 RPC 与搜索结果跳转覆盖
- 对齐右键菜单焦点归还断言并覆盖添加图层菜单焦点归还 E2E
- 覆盖文件树类型徽标语义色与装饰隐藏

## [0.5.0] - 2026-12-26

### 🚀 Features

- 非法日志文件确认与转换

### 🐛 Bug Fixes

- 只读工作区大文件打开与概览标尺交互

### 📚 Documentation

- 建立 AI 开发者评估基准

## [0.4.0] - 2026-12-19

### 🚀 Features

- 新增访问安全、请求校验、统一日志、gzip 日志支持并修复 e2e 回归

### 🐛 Bug Fixes

- 修正检视台折叠箭头方向并隔离输入态 Escape
- 修复 CLI 文件/文件夹路径参数不生效
- 清理悬空图层选中并避免 JSON 字段重复创建图层
- 统一等级术语与状态栏中文文案
- 修复书签异步加载请求竞态
- 修复后台索引缓存写回跨工作区污染与测试 flaky
- 稳定等待延迟缓存写回测试的线程启动
- 嵌套文件夹启停递归级联并防御祖先禁用图层
- 删除嵌套文件夹递归清理全部后代图层
- 输入态下让位图层撤销/跳转行/书签快捷键
- 按路径精确去重避免同名日志误激活旧文件
- 索引完成前捕获快照避免关闭竞态丢失缓存写回
- 搜索条件变化时重置搜索结果列表避免陈旧分页
- 管线结果更新时刷新搜索结果列表 hidden 状态
- 统一用户可见错误/加载/菜单文案为中文
- 插件 Widget 轮询间隔校验与乱序响应丢弃
- 反馈状态定时器重触发与卸载清理
- 图层同步校验非法 payload 并保证失败原子性
- F2 书签导航在输入态与已消费事件中让位
- 可点击按钮统一 pointer 光标并提供禁用态反馈
- 手动打开文件失败时清理 loading 状态避免骨架卡死
- 局部 Escape 隔离冒泡并忽略已消费的全局事件
- 装饰层同步退役旧统计 Worker 避免泄漏与过期统计
- 全局拖拽监听统一会话管理并在卸载时清理
- 搜索历史上限在加载与新增时强制生效
- 后端异常日志统一 [Module] 前缀并加契约防回归
- 切换到未缓存文件时清空旧书签状态避免跨文件泄漏
- 远程路径选择器支持 Esc 取消并补充模态语义
- 跳转行滚动重置定时器在卸载时清理
- 异步书签导航响应按文件隔离避免跨文件误跳转
- 搜索导航异步响应按文件与面板隔离
- 路径选择器关闭后焦点返回触发元素
- 打开失败路径不切换工作区避免创建 .loglayer 副作用
- 查找框 Alt+C/W/R 快捷键生效并阻止默认输入
- 会话内降低搜索历史上限时立即截断并写回
- 选中文本状态仅由激活面板上报并在失活/卸载时清空
- 连续书签导航乱序响应仅应用最新请求结果
- 搜索导航乱序与搜索条件变化时丢弃旧响应
- 损坏 gzip 打开失败不切换工作区并清理空缓存目录
- 合法 gzip 非法编码打开失败不残留解压缓存目录
- Sync_layers 显式校验 search_json 类型并保持失败原子性
- 诊断接口并发读取会话属性改为锁内快照避免竞态异常
- CLI 文件路径打开失败不提前切换工作区并保留已有工作区
- 应用含嵌套 FOLDER 的图层预设时重映射 groupId 避免不可见孤儿
- 添加图层下拉与工具栏按钮改为 click 激活并支持键盘操作与 Escape 关闭
- 命令面板过滤后自动选中首个可用命令避免高亮禁用项
- Open_file 缓存读取与并发工作区切换串行化消除打开失败竞态
- 工作区统一存储读写与并发工作区切换串行化消除已关闭连接竞态
- 管线 CacheStore 查询写回与并发工作区切换串行化
- 调试性能指示器与书签行 hover 改用语义主题 token 适配浅色主题
- 调试性能指示器同步实际行缓存计数并清理 StatusBar 死性能指标代码
- 修正帮助页等级/自动换行/访问控制文案与实际行为一致
- 路径选择器错误态与关闭按钮改用 lucide 矢量图标移除 emoji 字符
- 渲染缓存 key 包含图层类型避免不同类型串用结果
- 搜索与查找控件开关补充 aria-pressed 和按钮语义
- 保留查找模式按钮可见名称并补齐状态语义
- 侧栏分区与最近/历史文件项支持键盘操作并清理英文按钮后缀
- 检视台折叠分区、书签与搜索历史条目支持键盘操作
- 渲染层同步与关闭会话通过读锁串行化
- 搜索防抖按面板上下文隔离避免切换重置匹配位置
- 文件树目录刷新忽略旧请求迟到响应
- 命令面板键盘选中项自动滚动到可见区域
- F2 书签导航后滚动复位定时器不再被高亮更新取消
- 切换工作区重置会话保存哈希避免新工作区漏存
- 动态表单范围控件忠实展示 0 值与图层默认值
- 颜色配置控件对脏值与缺省值安全回退

### 🚜 Refactor

- 优化设计系统 Token、字号、模态可访问性与浅色主题
- 精简检视台摘要并改进 JSON Lines 过滤体验
- 清理未使用的 legacy MainLayout 死组件并补源码契约防护
- 清理未使用的 legacy hooks 并加防回流契约
- 清理未引用的旧版检视台预设与右键菜单组件
- 清理未引用的旧版 Contexts 与 SQL 查询解析工具

### 🧪 Testing

- 补充性能指示器低帧率/高内存状态语义色覆盖（改动行覆盖率）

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
