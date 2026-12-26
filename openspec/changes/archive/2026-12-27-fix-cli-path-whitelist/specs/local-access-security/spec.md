# Spec Delta

## ADDED Requirements

### Requirement: CLI 位置参数与 Ready 必须执行允许根目录白名单校验

`CliOpenPaths` 提交的路径与启动时 CLI 位置参数 MUST 在打开文件或切换工作区前执行 `path_allowed` 真实路径校验（包含 `~` 展开与符号链接解析）；白名单外路径 MUST 被跳过并输出带 `[CLI]` 前缀的错误日志，不得创建文件会话、不得切换当前工作区。`Ready` 响应中每个越界路径 MUST 返回 `ok=false`，白名单内合法路径 MUST 保持原有打开/目录切换行为。

#### Scenario: 越界 CLI 文件与目录被跳过

- **WHEN** 白名单为目录 A，`CliOpenPaths` 同时提交 A 内 `app.log`、目录 B 内 `secret.log` 与目录 B 本身，随后 `Ready`
- **THEN** 仅 `app.log` 对应结果 `ok=true` 且出现在打开文件列表
- **AND** 越界文件与越界目录对应结果 `ok=false`
- **AND** 当前工作区保持为 A（不切换到 B）

#### Scenario: 启动位置参数越界打印错误并跳过

- **WHEN** 以 `--allowed-root A` 启动并附带白名单外路径 B/app.log
- **THEN** 启动校验输出 `[CLI] Path outside allowed roots: ...` 且该路径不进入待打开队列
- **AND** 白名单内合法文件仍按原有流程校验/打开
