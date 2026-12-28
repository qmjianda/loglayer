# workspace-search Specification

## Purpose
让用户一次搜索整个工作区，并从结果直接打开对应文件行，补足当前仅支持单文件搜索的缺口。

## Requirements

### Requirement: 后端工作区搜索

系统 SHALL 提供工作区搜索接口，使用本地 ripgrep 搜索指定工作区根目录，并按文件分组返回匹配行。

#### Scenario: 跨文件搜索

- **WHEN** 工作区内两个文件都包含查询词
- **THEN** 返回结果按文件分组，包含绝对路径、文件名、1-based 行号和行内容
- **AND** 总匹配数不超过请求上限

#### Scenario: 搜索选项

- **WHEN** 用户启用正则、区分大小写或全字匹配
- **THEN** 后端按对应 ripgrep 参数执行搜索
- **AND** 关闭区分大小写时大小写不敏感

#### Scenario: 结果上限

- **WHEN** 匹配数超过 `max_results`
- **THEN** 返回前 `max_results` 条并标记 `truncated: true`
- **AND** 不继续输出剩余匹配

#### Scenario: 工作区不可用

- **WHEN** 根目录不存在或不是目录
- **THEN** 返回可读的错误信息，而不是 500

### Requirement: 工作区搜索视图

系统 SHALL 提供独立的工作区搜索侧栏视图，不覆盖当前文件的搜索状态；支持 `Ctrl/Cmd + Shift + F` 和命令面板打开。

#### Scenario: 打开视图并搜索

- **WHEN** 用户打开工作区搜索视图并输入关键词回车
- **THEN** 显示加载状态，随后按文件分组展示结果
- **AND** 命中文本高亮

#### Scenario: 无工作区或无结果

- **WHEN** 尚未打开工作区
- **THEN** 提示先打开工作区文件夹
- **WHEN** 查询无匹配
- **THEN** 显示“没有找到匹配”的空态

#### Scenario: 点击结果跳转

- **WHEN** 用户点击某条匹配
- **THEN** 系统打开该文件（已打开则激活）并定位到对应行
- **AND** 文件尚未加载完成时，在加载完成后执行跳转

### Requirement: 搜索错误与截断提示

系统 SHALL 在工作区搜索失败时显示错误和重试入口；结果被截断时显示“仅显示前 N 条”。

#### Scenario: 搜索失败

- **WHEN** 后端返回错误或请求失败
- **THEN** 显示错误文案和重试按钮，不清空用户输入

#### Scenario: 结果被截断

- **WHEN** 后端返回 `truncated: true`
- **THEN** 结果底部提示结果已截断，建议缩小范围或关键词

### Requirement: 工作区搜索请求控制

系统 SHALL 取消上一次未完成的工作区搜索，并在加载中忽略重复 Enter 提交；结果点击在文件存在过滤层时 SHALL 通过 physical→visual 转换定位。

#### Scenario: 重复提交

- **WHEN** 搜索加载中用户再次按 Enter
- **THEN** 不发起第二个并发请求

#### Scenario: 取消旧请求

- **WHEN** 新搜索开始时旧搜索仍在途
- **THEN** 旧请求被 abort，旧响应不覆盖新结果

#### Scenario: 过滤文件定位

- **WHEN** 工作区结果指向一个启用了过滤层的已打开文件
- **THEN** 点击后定位到该 physical 行对应的可见位置

### Requirement: 大结果集离屏渲染

系统 SHALL 对工作区搜索结果行使用浏览器离屏渲染提示（`content-visibility: auto`），减少大量结果时的布局/绘制开销。

#### Scenario: 1000 条结果

- **WHEN** 工作区搜索返回大量结果
- **THEN** 屏幕外结果行不参与完整布局与绘制
- **AND** 滚动到结果时仍可正常点击

### Requirement: 工作区搜索视图状态保持

系统 SHALL 在工作区搜索视图被其他侧栏视图替代或应用打开帮助文档时保留当前查询、搜索配置与结果；返回工作区搜索视图后 SHALL 恢复此前状态，不得因组件卸载而清空。

#### Scenario: 切换侧栏视图后恢复

- **WHEN** 用户在工作区搜索中执行查询并得到结果
- **AND** 切换到资源管理器或普通搜索视图后再切回工作区搜索
- **THEN** 输入框仍显示原查询与配置
- **AND** 结果列表仍显示原匹配，不需要重新搜索
- **AND** 切换工作区根目录后状态重置

#### Scenario: 打开帮助时侧栏保持

- **WHEN** 用户在工作区搜索有结果时点击“帮助与 API”
- **THEN** 主内容区域显示帮助文档
- **AND** 侧栏仍显示此前的工作区搜索视图与结果

### Requirement: 工作区搜索跳转高亮

系统 SHALL 在用户点击工作区搜索结果后，将产生该结果的查询词与搜索配置应用到目标文件的面板级搜索状态，并定位到对应物理行；目标行与命中文本 SHALL 可见高亮。

#### Scenario: 跳转后命中词高亮

- **WHEN** 用户点击一条内容为 `ERROR timeout` 的工作区搜索结果
- **THEN** 系统打开该文件并定位到对应行
- **AND** `ERROR` 在日志视图中以搜索高亮样式显示
- **AND** 目标行以当前行样式高亮

#### Scenario: 已打开的后台文件

- **WHEN** 目标文件已在其他标签页打开但未激活
- **THEN** 点击结果激活该标签页并应用同样的高亮与定位
- **AND** 不覆盖其他标签页的搜索状态

### Requirement: 工作区搜索错误表达式反馈

系统 SHALL 在用户以正则模式提交非法表达式时显示可读错误与重试入口，不得显示“没有找到匹配”的空态。

#### Scenario: 非法正则表达式

- **WHEN** 用户开启正则并搜索 `[`
- **THEN** 视图显示包含“正则/表达式无效”语义的错误信息
- **AND** 保留用户输入与当前搜索配置
- **AND** 提供重试入口

### Requirement: 工作区匹配行解析健壮性

系统 SHALL 依据结构化的 ripgrep 匹配记录解析文件路径、1-based 行号与行内容；当文件路径或行内容包含冒号等分隔字符时，路径、行号和内容不得错位。

#### Scenario: 路径或内容含冒号

- **WHEN** 工作区中的文件名或匹配行内容包含 `:`
- **THEN** 返回结果的路径、行号和内容仍分别正确
- **AND** 点击结果仍能定位到正确行

### Requirement: 工作区搜索覆盖 gzip 日志的解压内容

`search_workspace` MUST 对根目录下的 `.gz` 日志先解压到受管缓存（优先工作区 `.loglayer/decompressed/`，不可写时回退受管临时目录），再按解压后的文本行进行匹配：返回的文件分组 MUST 使用原始 `.gz` 路径与文件名，`line` 为解压文本的 1-based 行号，`content` 为解压文本命中行；损坏或无法解压的 `.gz` MUST 被跳过而不使整个搜索失败。

#### Scenario: 命中 gzip 日志解压内容

- **WHEN** 工作区根目录含 `app.log.gz`，解压后第 2 行为 `needle in gzip log`，用户搜索 `needle`
- **THEN** 结果恰好包含 1 条命中，文件路径以 `app.log.gz` 结尾、名称为 `app.log.gz`
- **AND** 命中行号为 2 且行内容包含 `needle in gzip log`

#### Scenario: 损坏的 gzip 不影响其他文件

- **WHEN** 目录同时含损坏的 `.gz` 与包含查询词的普通 `.log`
- **THEN** 损坏 `.gz` 被跳过，普通 `.log` 的命中仍正常返回

#### Scenario: 白名单内符号链接不泄漏外部内容

- **WHEN** 配置 allowed-root 为工作区目录，目录内存在指向白名单外日志文件或目录的符号链接
- **THEN** 工作区搜索与递归日志列表不读取/不展开白名单外的文件内容与目录项

### Requirement: 工作区搜索非法正则返回可读中文错误语义

`search_workspace` 在 `regex=true` 且查询表达式无法编译时必须返回 `InvalidInput` 错误且 `message` 包含中文“搜索表达式无效”及原始解析细节，使前端错误态保留输入/配置并提供重试入口，而不是只显示底层英文 `regex parse error`。合法表达式、普通文本查询与其它错误（目录不存在等）行为保持不变。

#### Scenario: 非法正则表达式

- **WHEN** 用户开启正则并提交 `[`
- **THEN** `SearchWorkspace` 返回 `InvalidInput` 错误
- **AND** 错误消息包含“搜索表达式无效”语义与正则细节
- **AND** 前端工作区搜索面板显示错误文案与重试按钮，保留用户输入与配置

#### Scenario: 合法正则不受影响

- **WHEN** 用户以正则 `ERROR\\d+` 搜索工作区
- **THEN** 搜索正常返回文件分组匹配结果

### Requirement: 工作区搜索截断标记仅在实际超出上限时置位

`search_workspace` 在匹配数恰好等于 `max_results` 且工作区（含当前文件剩余行与其它文件）没有更多匹配时 MUST 返回 `truncated: false`；仅当收满 `max_results` 后确实发现下一条匹配 MUST 返回前 `max_results` 条并置 `truncated: true`。MUST NOT 仅因上限已达到且后面还有不匹配行/无命中文件就误报截断。

#### Scenario: 恰好等于上限无误报

- **WHEN** 工作区含 2 条匹配的日志与无命中日志，查询 `max_results=2`
- **THEN** 返回 `total=2` 且 `truncated=false`

#### Scenario: 实际超出上限标记截断

- **WHEN** 工作区含 2 条匹配，查询 `max_results=1`
- **THEN** 返回 `total=1` 且 `truncated=true`

### Requirement: 工作区搜索资源上限与不完整结果提示

`search_workspace` MUST 尊重请求的 `max_results=0` 语义（不返回任何匹配），并在存在匹配或工作区文件数超过服务端枚举上限（2000）导致结果可能不完整时 MUST 返回 `truncated: true`；恰好达到上限且没有更多匹配/文件时 MUST NOT 误报截断。前端工作区搜索视图在 `truncated: true` 且总匹配数为 0 时 MUST 显示结果可能不完整的提示，不得只展示误导性的「没有找到匹配」空态。

#### Scenario: 请求零上限

- **WHEN** 日志含匹配行，用户通过 RPC 请求 `max_results=0`
- **THEN** 返回 `total=0` 且不包含文件分组
- **AND** 因仍有匹配未返回而标记 `truncated=true`
- **AND** 工作区没有匹配时 `max_results=0` 返回 `truncated=false`

#### Scenario: 文件枚举达到上限

- **WHEN** 工作区包含超过 2000 个可搜索日志文件且查询仍有命中
- **THEN** 最多扫描前 2000 个文件并返回其中匹配
- **AND** 结果必须标记 `truncated=true`，不得静默遗漏其余文件
- **AND** 恰好 2000 个文件且无更多文件时不误报截断

#### Scenario: 零结果但结果不完整的前端提示

- **WHEN** 工作区搜索返回 `files: []`、`total: 0`、`truncated: true`
- **THEN** 视图显示「没有找到匹配」的同时显示「部分文件未搜索，结果可能不完整」提示

### Requirement: 工作区匹配行内容按统一字节上限截断

`search_workspace` 返回的每条匹配行 `content` MUST 经共享行内容截断契约处理：移除 CR、行内 LF 替换为空格，按 UTF-8 字符边界最多保留 10000 字节，并在发生截断时追加 `... [truncated]`；未超过上限的行内容与行首 BOM 字符 MUST 保持原样。该行为 MUST 与渲染/导出的 10000 字节截断契约一致，避免超长日志行导致响应与界面无界放大。

#### Scenario: 超长 ASCII 匹配行截断

- **WHEN** 工作区日志某行包含 10000 字节以上的 ASCII 内容并命中查询
- **THEN** 返回的 `content` 仅包含前 10000 字节并追加 `... [truncated]`
- **AND** `line` 仍为正确的 1-based 物理行号

#### Scenario: 多字节 UTF-8 边界截断

- **WHEN** 超长匹配行由 3 字节中文字符组成且第 10000 字节落在字符内部
- **THEN** 截断结果回退到最近 UTF-8 字符边界（9999 字节）并追加 `... [truncated]`
- **AND** `content` 为合法 UTF-8 且长度不超过截断上限加标记

#### Scenario: 短行与行首 BOM 不受影响

- **WHEN** 匹配行长度未超过 10000 字节（含行首 `U+FEFF` 字符）
- **THEN** `content` 与原始解码行内容一致，不追加截断标记
