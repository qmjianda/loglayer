# Proposal

## Why

旧 Python `AccessPolicy.resolve` 的令牌解析为：

```python
raw_token = token if token is not None else env.get("LOGLAYER_TOKEN")
resolved_token = (raw_token or "").strip() or None
```

即：显式 CLI 令牌（包括空串/纯空白）优先于环境变量，且结果裁剪前后空白、空串视为未配置（回环无鉴权、非回环自动生成）。原生 Rust `AccessPolicy::resolve` 与旧行为不一致：

1. 非空令牌不裁剪空白：`--token "  secret  "` 或 `LOGLAYER_TOKEN="  secret  "` 期望值为 `"  secret  "`，与 `Bearer secret` 客户端不匹配；
2. CLI 令牌为空/纯空白时会回退读取 `LOGLAYER_TOKEN`，而旧语义中显式空 CLI 令牌覆盖环境变量并解析为未配置。

先红：新增测试 `token_resolution_trims_whitespace_for_cli_and_env`；`AccessPolicy::resolve("127.0.0.1", Some("  secret-token  "), ...)` 初始 `token=Some("  secret-token  ")`（期望 `Some("secret-token")`）。

## What Changes

- 新增纯函数 `resolve_token(cli_token, env_token)`：`cli_token.or(env_token)` 后 `trim()`，空串过滤为 `None`，完整复现旧 Python 优先级与空白语义。
- `AccessPolicy::resolve` 改用 `resolve_token(token, env::var("LOGLAYER_TOKEN").ok())`；后续自动生成/鉴权逻辑不变。
- 补充单测覆盖 CLI 空白裁剪、命中比较、CLI 覆盖 env、显式空白/空 CLI 不回退 env、env 空白/缺失与空白比较。

## Capabilities

### Modified Capabilities

- `local-access-security`：访问令牌解析裁剪前后空白，显式 CLI 令牌（含空白/空串）优先于 `LOGLAYER_TOKEN`，空结果视为未配置并按主机规则决定是否自动生成。

## Impact

- 本地宿主：`crates/loglayer-local/src/access.rs`
- 无协议/前端变化、不改版本号。
