# documentation-accuracy Specification

## Purpose
定义项目公开文档与实现的一致性要求：索引、文件监视、运行时版本与内存限制等描述必须与代码、基准和 CI 配置一致，防止文档漂移误导用户。

## Requirements

### Requirement: 索引文档与实现/实测一致

`docs/INDEXING_OPTIMIZATION.md` SHALL 描述当前实际索引实现（单线程 `re.finditer` + `array('Q')`），性能数字 MUST 与 `docs/BENCHMARKS.md` 同 fixture 口径一致；未落地方案 MUST 标注为已否决并说明原因，不得作为当前推荐。

#### Scenario: 当前实现描述

- **WHEN** 阅读索引文档
- **THEN** 能看到 `IndexingWorker.run` 的单线程扫描方式与进度上报
- **AND** 不存在“当前 23s”或未引入的 multiprocessing 推荐代码

#### Scenario: 基线口径

- **WHEN** 文档引用 1.3GB / 22.9M 行性能
- **THEN** 数字 MUST 与 `docs/BENCHMARKS.md` 一致
- **AND** 给出复现命令

### Requirement: e2e 生命周期说明一致

`AGENTS.md` 对 e2e 服务复用的描述 MUST 前后一致：默认杀掉既有 12345/3000 进程并重启，`--reuse`/`LOGLAYER_E2E_REUSE=1` 才复用。

#### Scenario: 查找复用说明

- **WHEN** 在 `AGENTS.md` 搜索“复用”
- **THEN** 所有位置都表达“默认不复用、显式开关才复用”
- **AND** 不存在“e2e 会复用已在跑的实例”的绝对表述

### Requirement: 运行时版本声明一致

README 与 AGENTS 中的 Node 版本要求 MUST 与 `package.json` 的 `engines`、`.nvmrc` 和 CI 矩阵一致，不得继续声明已不再验证的 Node 版本。

#### Scenario: Node 要求与工程配置一致

- **WHEN** 读者查看 README 的源码运行要求
- **THEN** Node 最低版本与 `package.json` engines 和 `.nvmrc` 一致
- **AND** 不出现 Node 18 或 Node 20 等已不再支持的版本声明

### Requirement: 文件监视描述与实现一致

README 与 AGENTS 描述文件监视行为时 MUST 反映当前的增量刷新能力：追加只分析新增行，截断/替换/轮转触发重建；不得保留“检测变化但不会自动重建索引”的过期表述。

#### Scenario: 英文 README 描述增量刷新

- **WHEN** 读者查看英文 README 的 File watching 能力
- **THEN** 描述说明追加内容会被增量索引
- **AND** 不再声称当前版本不会自动重建索引

#### Scenario: 轮询间隔与实现一致

- **WHEN** 读者查看文件监视轮询间隔
- **THEN** 文档中的间隔与前端实际轮询间隔一致

### Requirement: 内存限制描述准确

README 与 AGENTS 描述内存占用时 MUST 区分行偏移索引与完整行内容，不得声称应用会完整加载所有日志行。

#### Scenario: 限制说明只描述常驻索引

- **WHEN** 读者查看内存相关限制
- **THEN** 说明常驻内存主要来自行偏移索引
- **AND** 不出现“完整加载所有行”的表述

### Requirement: 编码支持说明与实现一致

README 与帮助页描述编码行为时 MUST 反映实际支持范围：自动检测常见编码（UTF-8、UTF-16、GBK、GB18030 等）、状态栏可手动切换编码；不得继续声称仅支持 UTF-8 或编码切换不可用。

#### Scenario: 英文 README 编码说明更新

- **WHEN** 读者查看英文 README 的已知限制或功能说明
- **THEN** 不再出现“decodes text as UTF-8”/“non-UTF-8 logs may contain replacement characters”的过期限制表述
- **AND** 说明支持自动检测与状态栏手动切换编码

#### Scenario: 中文 README 与帮助页一致

- **WHEN** 读者查看中文 README 或帮助页的编码说明
- **THEN** 不再声明“当前读取/搜索链路按 UTF-8 解码”或“仅支持 UTF-8”
- **AND** 说明可在状态栏切换编码

### Requirement: 内置帮助页与实现行为一致

HelpPanel SHALL 如实描述当前实现能力：等级图层列表 MUST 包含全部内置等级（`INFO`、`WARN`、`ERROR`、`DEBUG`、`TRACE`、`FATAL`）；设置能力说明 MUST NOT 声称可调整当前禁用的自动换行，并 SHALL 标注“虚拟滚动下自动换行暂不可用”；访问控制说明 MUST NOT 声称“当前版本没有用户认证”，并 SHALL 提及 `--token`、`--read-only`、`--allowed-root` 能力及非回环监听自动生成令牌提示。

#### Scenario: 等级图层说明

- **WHEN** 用户打开帮助页查看等级图层描述
- **THEN** 文案包含 `INFO、WARN、ERROR、DEBUG、TRACE、FATAL`

#### Scenario: 设置说明不误导自动换行

- **WHEN** 用户打开帮助页查看工作区数据与设置说明
- **THEN** 文案说明虚拟滚动下自动换行暂不可用，不再将其列为可调整设置

#### Scenario: 访问控制说明与 CLI 实现一致

- **WHEN** 用户查看帮助页“服务与 API”段落
- **THEN** 不再出现“当前版本没有用户认证”
- **AND** 提及 `--token` 令牌鉴权、`--read-only` 只读模式、`--allowed-root` 目录限制与非回环监听自动令牌提示
