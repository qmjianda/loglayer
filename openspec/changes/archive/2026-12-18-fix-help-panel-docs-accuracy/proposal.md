# Proposal

## Why

内置帮助页（HelpPanel）存在多处与实际行为不一致，违背 `documentation-accuracy`：

- 等级图层说明只列 `INFO、WARN、ERROR、DEBUG、FATAL`，遗漏实际支持的 `TRACE`（README 已列 TRACE）；
- 设置面板说明声称可调整“换行”，但自动换行在虚拟滚动下明确禁用（SettingsPanel 标为“当前不可用”）；
- 服务与 API 段落声称“当前版本没有用户认证”，与已实现的 `--token` Bearer 鉴权、`--read-only` 只读模式、`--allowed-root` 路径白名单以及非回环监听自动生成令牌相矛盾，会误导用户对网络安全的判断。

## What Changes

- 等级图层说明补充 `TRACE`。
- 设置说明移除“换行”可调表述，明确“虚拟滚动下自动换行暂不可用”。
- 访问控制说明改为如实描述 `--token` / `--read-only` / `--allowed-root` 与非回环自动令牌行为。
- 扩展 `HelpPanel.test.tsx` 增加文档一致性断言（先红后绿）。

## Capabilities

### Modified Capabilities

- `documentation-accuracy`：补充内置帮助页与等级/设置/访问控制实现一致性的契约。

## Impact

- 前端：`frontend/src/components/HelpPanel.tsx`、`frontend/src/components/HelpPanel.test.tsx`。
