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
