# file-encoding-support Specification

## Purpose
让 LogLayer 自动识别常见日志文件编码并允许用户手动切换，使读取、搜索、过滤、统计、时间索引、导出与文件监视始终基于同一编码视图，中文 GBK/GB18030 与 UTF-16 日志不再出现乱码或漏匹配。

## Requirements

### Requirement: 自动检测常见日志编码

系统 SHALL 在打开文件时自动检测编码，优先级为 BOM、无 BOM UTF-16 启发式、严格 UTF-8 校验、成熟编码检测器、UTF-8 回退；文件加载完成信号 MUST 包含编码 id、显示标签与来源。测试覆盖 UTF-8（含 BOM）、UTF-16 LE/BE（含/不含 BOM）、GBK、GB18030、Big5、Shift_JIS、EUC-KR。

#### Scenario: BOM 优先识别

- **WHEN** 打开带 UTF-8 BOM 的文件
- **THEN** 会话编码为 `utf-8`，来源为 `bom`
- **AND** 首行内容不包含 U+FEFF 字符

#### Scenario: UTF-16 BOM 与无 BOM

- **WHEN** 打开带 UTF-16 LE 或 BE BOM 的文件
- **THEN** 会话编码分别为 `utf-16-le` 或 `utf-16-be`
- **WHEN** 打开无 BOM 但包含大量 NUL 字节分布的 UTF-16 日志
- **THEN** 系统识别对应端序并按该编码解码

#### Scenario: GBK 与 GB18030 自动识别

- **WHEN** 打开 GBK 或 GB18030 编码的中文日志
- **THEN** 系统检测为 `gbk` 或 `gb18030`
- **AND** 中文内容按原字符正确显示

#### Scenario: UTF-8 快速路径

- **WHEN** 打开普通 UTF-8/ASCII 日志
- **THEN** 会话编码为 `utf-8`，无需依赖检测器误判即可得到正确内容

### Requirement: 统一解码与行边界语义

所有文件内容读取路径 SHALL 使用会话编码解码，并按该编码的行分隔符字节模式切分物理行；非 UTF-16 编码保持与现有 UTF-8 相同的字节偏移布局。

#### Scenario: 物理行读取与预览

- **WHEN** 读取 GBK 或 UTF-16 文件的可见行、指定索引预览与搜索结果页
- **THEN** 返回的文本正确还原中文与 ASCII 内容
- **AND** 不出现替换字符或遗留 NUL 字符

#### Scenario: 编码感知的行索引

- **WHEN** 为 UTF-16 LE/BE 文件建立行偏移索引
- **THEN** 行偏移按两字节换行序列切分
- **AND** 行数与同内容 UTF-8 文件一致

### Requirement: 编码一致的搜索、过滤、统计与时间索引

搜索、过滤、级别统计与时间范围预过滤 SHALL 使用会话编码：ripgrep 调用 MUST 传递对应 `--encoding`（UTF-8 默认路径保持不变），Python 侧解码 MUST 使用同一编码；UTF-16 时间索引不得依赖 UTF-8 bytes 正则快速路径。

#### Scenario: 中文搜索与过滤

- **WHEN** 对 GBK/GB18030/UTF-16 文件搜索或过滤中文关键词
- **THEN** 匹配行与同内容 UTF-8 文件一致
- **AND** 返回的预览内容无乱码

#### Scenario: 级别统计与时间过滤

- **WHEN** 对非 UTF-8 文件计算日志级别统计或应用时间范围图层
- **THEN** 统计计数与可见行结果与同内容 UTF-8 文件一致

### Requirement: 手动切换编码与自动检测恢复

系统 SHALL 支持在文件打开后手动切换编码并恢复自动检测；切换 MUST 更新会话编码、重建必要索引与缓存、并使派生结果失效后重新计算当前图层/搜索。

#### Scenario: 状态栏切换编码

- **WHEN** 用户在状态栏把当前文件的编码从自动检测的 UTF-8 改为 GBK
- **THEN** 后端切换到 `gbk` 并重建/刷新当前视图
- **AND** 文件加载信号更新为 `gbk` 与手动来源
- **AND** 行内容、搜索结果与统计按 GBK 重新计算

#### Scenario: 恢复自动检测

- **WHEN** 用户在选择器中选择“自动检测”
- **THEN** 后端重新按照检测优先级识别文件编码
- **AND** 信号来源恢复为自动检测结果

#### Scenario: 无效编码不破坏当前会话

- **WHEN** 请求切换为未知或不受支持的编码
- **THEN** 切换失败并返回失败结果
- **AND** 当前会话编码、偏移与内容保持不变

### Requirement: 编码感知的文件监视与缓存

文件监视追加/截断/替换、行偏移持久化缓存与计算缓存 SHALL 与编码保持一致：追加按当前编码行分隔符增量切分；手动覆盖时替换沿用覆盖编码，自动模式下替换重新检测；缓存键 MUST 区分编码，编码变化后不得命中旧编码结果。

#### Scenario: 追加监听按编码切分

- **WHEN** 监视的 GBK 或 UTF-16 日志追加了新行
- **THEN** 新增偏移按当前编码的换行字节序列识别
- **AND** 新行内容正确解码并可用搜索/过滤处理

#### Scenario: 替换自动重检编码

- **WHEN** 自动模式下的监视文件被替换为不同编码内容
- **THEN** 系统重新检测编码并按新编码重建索引与显示

#### Scenario: 缓存区分编码

- **WHEN** 同一文件先后以 UTF-8 与 UTF-16 打开或切换编码
- **THEN** 行偏移缓存与过滤/搜索缓存按编码隔离或失效
- **AND** 不返回上一编码的旧结果

### Requirement: 状态栏编码展示与选项

系统 SHALL 暴露稳定的受支持编码列表（id 与显示标签），前端状态栏展示当前文件的检测/选择结果，并允许从列表选择编码或“自动检测”。

#### Scenario: 展示自动检测结果

- **WHEN** 文件以自动检测的 GBK 打开
- **THEN** 状态栏编码控件显示 GBK 与自动检测语义

#### Scenario: 编码列表稳定

- **WHEN** 前端请求支持编码或后端归一化别名
- **THEN** 每个受支持编码都有稳定 id、显示标签、Python 解码器与 ripgrep 编码名映射
- **AND** 常见别名（如 utf8、gb2312、cp936、utf-16le）归一化到对应 id

### Requirement: CJK 编码自动检测区分脚本与 GB18030 四字节序列

自动编码检测 MUST 在长/短样本下正确区分 GBK、GB18030、Big5、Shift_JIS、EUC-JP、EUC-KR：日文假名、韩文谚文、汉字与全角标点分别作为对应候选的可信字符，半角片假名范围与不合语法的小假名不得使错误候选占优；含 GB18030 四字节序列的样本 MUST 返回 `gb18030` 而不是 `gbk`。

#### Scenario: 长样本日/韩/繁体与欧日编码

- **WHEN** 分别打开 Big5、Shift_JIS、EUC-JP、EUC-KR 编码的 10 行日志样本
- **THEN** 检测结果分别为 `big5`、`shift_jis`、`euc-jp`、`euc-kr`

#### Scenario: 短 CJK 样本

- **WHEN** 样本为 GBK「中文测试」「错误 ERROR」、Big5「中文測試」、Shift_JIS「エラー」或 EUC-KR「오류」
- **THEN** 检测结果分别为对应编码，不被误判为 GBK/EUC-JP/windows-1252

#### Scenario: GB18030 四字节字符

- **WHEN** 日志包含 `错误 𠀀 中文搜索` 并以 GB18030 编码保存
- **THEN** 自动检测结果为 `gb18030`
- **AND** 不含四字节序列的 GBK 样本仍检测为 `gbk`

### Requirement: UTF-16 行分隔符按码元对齐切分

`LineIndex`/`RawLineIter` 对 UTF-16 LE/BE 的两字节行分隔符 MUST 仅在码元对齐（相对文件起点的偶数偏移）位置识别；相邻码元高低字节拼出的伪换行序列 MUST NOT 被当作行分隔符。合法 UTF-16 日志的行数、原始行字节与解码文本 MUST 与同内容 UTF-8 文件一致。

#### Scenario: UTF-16BE 跨码元伪换行不切行

- **WHEN** UTF-16BE 内容为 `一`（`4E 00`）+ `U+0A10`（`0A 10`）+ 换行 + `ok` + 换行
- **THEN** 行数为 2
- **AND** 第 0 行解码文本为 `一\u{0A10}`，第 1 行为 `ok`

#### Scenario: UTF-16LE 跨码元伪换行不切行

- **WHEN** UTF-16LE 内容为 `U+0A10`（`10 0A`）+ `一`（`00 4E`）+ 换行 + `ok` + 换行
- **THEN** 行数为 2，第 0 行解码文本为 `\u{0A10}一`，第 1 行为 `ok`
- **AND** 两行原始字节长度均为 4
