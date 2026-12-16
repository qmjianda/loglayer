# workspace-restore-safety Specification

## Purpose
工作区异步恢复期间检测外部文件列表变更（用户打开/关闭文件）并取消迟到恢复结果，避免清空/覆盖用户刚打开的文件与激活状态；无用户操作时保持原有恢复生命周期。

## Requirements

### Requirement: 工作区恢复不得覆盖用户文件操作

工作区切换触发的异步恢复（布局/配置）期间，若用户主动打开或修改文件列表，SHALL 取消本次恢复结果的应用：不得清空或覆盖当前文件列表与激活文件，不得为被取消的恢复配置调用 `openFile`。无用户操作时 SHALL 保持现有恢复流程与 `pending/ready/empty` 生命周期。

#### Scenario: 无保存配置时用户已打开文件

- **WHEN** 工作区恢复读取未返回，用户打开 b.log，随后读取返回无配置
- **THEN** b.log 仍在文件列表中且保持激活，不显示 pending 恢复态

#### Scenario: 有保存配置时用户已打开文件

- **WHEN** 恢复读取未返回，用户打开 b.log，随后返回包含 a.log 的保存配置
- **THEN** 文件列表仍为 b.log，不打开 a.log，不覆盖激活状态

#### Scenario: 布局读取期间用户打开文件

- **WHEN** 布局读取未返回时用户打开 b.log，随后布局/配置返回
- **THEN** 用户文件与激活状态保留

### Requirement: E2E 文件面板确定性状态

文件面板容器 SHALL 暴露目标文件路径与加载状态（loading/ready/empty），E2E 在断言日志内容前 MUST 等待目标文件面板进入 ready 并可见。

#### Scenario: 打开或点击搜索结果

- **WHEN** E2E 打开文件或点击工作区搜索结果
- **THEN** helper 等待该路径面板 ready 后再获取日志视图并断言文本
