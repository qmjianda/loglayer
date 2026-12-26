# Spec Delta

## ADDED Requirements

### Requirement: 访问 URL 令牌查询值百分号编码

启动/提示输出的带令牌访问 URL MUST 对 `token` 查询值进行 URL 百分号编码（保留 RFC 3986 unreserved 字符 `A-Za-z0-9-._~`，其余字节编码为 `%XX`）；普通字母数字令牌的输出 MUST 保持不变；已有查询参数时 MUST 使用 `&token=` 追加。浏览器按查询参数解码后 MUST 能还原原始令牌用于 `/rpc?token=` 鉴权。

#### Scenario: 特殊字符令牌生成可解析 URL

- **WHEN** 显式令牌为 `a b&c=d#e+f/g?h%i中`
- **THEN** 访问 URL 为 `http://127.0.0.1:12345?token=a%20b%26c%3Dd%23e%2Bf%2Fg%3Fh%25i%E4%B8%AD`
- **AND** 查询参数解码结果为原始令牌

#### Scenario: 普通令牌与已有查询

- **WHEN** 令牌为 `abc` 或无令牌
- **THEN** 输出分别保持 `...?token=abc` 与原始 URL 不变
- **WHEN** URL 已包含 `?x=1`
- **THEN** 追加为 `?x=1&token=...`
