# file-tree-navigation Specification

## Purpose
让文件树具备常见编辑器资源管理器的右键操作、键盘导航和清晰的状态反馈，并在明暗主题下保持一致。

## Requirements

### Requirement: 文件树右键菜单

系统 SHALL 在文件/文件夹行右键时显示中文菜单，至少包含打开/展开、复制路径、刷新目录、关闭文件、从历史中移除。不可用操作 SHALL 禁用。

#### Scenario: 文件右键

- **WHEN** 用户右键点击文件树中的文件
- **THEN** 菜单显示“打开”“复制路径”
- **AND** 文件当前已打开时显示“关闭文件”
- **AND** 文件仅存在于历史时显示“从历史中移除”

#### Scenario: 文件夹右键

- **WHEN** 用户右键点击文件夹
- **THEN** 菜单显示“展开/折叠”“复制路径”“刷新”
- **AND** 不显示关闭文件

#### Scenario: 复制路径反馈

- **WHEN** 用户选择“复制路径”
- **THEN** 绝对路径写入剪贴板并显示“已复制文件路径”提示

### Requirement: 文件树键盘导航

系统 SHALL 为文件树行提供 tree 语义与键盘操作：Enter/Space 打开文件或展开文件夹，ArrowRight 展开文件夹，ArrowLeft 折叠文件夹。

#### Scenario: 键盘打开文件

- **WHEN** 焦点位于文件行且用户按下 Enter 或 Space
- **THEN** 调用打开文件回调

#### Scenario: 键盘展开文件夹

- **WHEN** 焦点位于折叠的文件夹行且用户按下 ArrowRight
- **THEN** 文件夹展开
- **WHEN** 用户按下 ArrowLeft
- **THEN** 文件夹折叠

#### Scenario: tree 语义

- **WHEN** 文件树渲染
- **THEN** 行具有 `role="treeitem"`、`aria-level` 与文件夹的 `aria-expanded`
- **AND** 选中文件行具有 `aria-selected="true"`

### Requirement: 文件树状态与主题

系统 SHALL 使用中文加载/空状态，并在浅色主题下使用主题变量显示行、悬停、选中与加载状态。

#### Scenario: 加载与空目录

- **WHEN** 文件夹内容加载中
- **THEN** 显示“加载中…”
- **WHEN** 文件夹为空
- **THEN** 显示“空文件夹”

#### Scenario: 浅色主题文件树

- **WHEN** 浅色主题下展开文件树
- **THEN** 行文字、悬停背景、选中背景和加载提示使用浅色主题
- **AND** 已打开文件的绿色状态点仍清晰可见

### Requirement: 工作区根名称规范化

系统 SHALL 在路径带尾斜杠时仍显示目录 basename（如 `audit-ws`），不得回退为完整路径。

#### Scenario: 尾斜杠路径

- **WHEN** 选择 `/tmp/opencode/audit-ws/`
- **THEN** 根节点显示 `audit-ws`

### Requirement: 内部目录过滤

系统 SHALL 在文件树与路径选择器中隐藏内部 `.loglayer` 目录。

#### Scenario: 显示工作区

- **WHEN** 工作区包含 `.loglayer/workspace.db`
- **THEN** 文件树和选择器不显示 `.loglayer`

### Requirement: 大目录离屏渲染

系统 SHALL 对文件树行使用浏览器离屏渲染提示（`content-visibility: auto`），减少展开大目录时的布局/绘制开销。

#### Scenario: 展开大目录

- **WHEN** 用户展开包含大量文件的目录
- **THEN** 屏幕外行不参与完整布局与绘制
- **AND** 键盘/鼠标交互保持正常

### Requirement: 侧栏分区与最近/历史文件项键盘可操作

左侧栏“资源管理器 / 最近文件 / 历史文件”分区标题 SHALL 具备按钮角色、键盘焦点与 `aria-expanded` 状态，并支持 Enter/Space 折叠与展开（清空按钮等嵌套交互不冒泡触发折叠）。最近文件与历史文件条目 SHALL 具备按钮角色与键盘焦点，支持 Enter/Space 打开/激活；嵌套移除按钮 SHALL 声明 `type="button"` 与显式可访问名称，且其键盘/点击不得触发父条目打开。“浏览并打开”按钮文案 SHALL 为纯中文并声明 `type="button"`。

#### Scenario: 分区标题键盘折叠

- **WHEN** 焦点位于“资源管理器”分区标题且用户按下 Enter 或 Space
- **THEN** 分区折叠/展开切换且 `aria-expanded` 同步更新
- **AND** 最近文件/历史文件分区标题同样支持键盘切换

#### Scenario: 最近/历史文件键盘打开

- **WHEN** 焦点位于最近文件或历史文件条目且用户按下 Enter 或 Space
- **THEN** 分别调用 `onOpenRecent` 或 `onFileActivate`
- **AND** 嵌套移除按钮执行移除操作且不触发打开

#### Scenario: 侧栏按钮文案与语义

- **WHEN** 渲染“浏览并打开”按钮
- **THEN** 可访问名称精确为“浏览并打开”，不包含英文 `(Open)` 后缀
- **AND** 按钮声明 `type="button"`

### Requirement: 文件树目录请求竞态隔离

文件树节点加载目录内容 SHALL 为每次请求分配单调递增序号；只有序号仍为最新的请求才允许提交目录内容或错误状态。刷新目录、节点路径变化或组件卸载 SHALL 使之前尚未完成的目录请求失效，较早请求的迟到响应 MUST NOT 覆盖较新请求的结果。

#### Scenario: 刷新期间旧请求迟到不覆盖新结果

- **WHEN** 首次目录请求仍在等待时用户通过右键菜单刷新目录，新请求先返回 `new.log`，随后旧请求返回 `stale.log`
- **THEN** 文件树继续显示 `new.log`
- **AND** `stale.log` 不出现

#### Scenario: 路径变化或卸载使在途请求失效

- **WHEN** 目录请求尚未完成时节点路径变化或组件卸载
- **THEN** 迟到的成功/失败响应被丢弃
- **AND** 不更新已卸载节点或新路径节点的目录状态
