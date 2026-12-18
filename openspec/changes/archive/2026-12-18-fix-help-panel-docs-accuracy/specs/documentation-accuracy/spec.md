# Spec Delta

## ADDED Requirements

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
