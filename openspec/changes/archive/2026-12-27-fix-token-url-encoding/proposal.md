# Proposal

## Why

`access::url_with_token` 直接将原始令牌拼入查询串 `?token={token}`：

- 用户显式配置含 `&`、`#`、空格、`+`、`%`、非 ASCII 等字符的令牌时，启动打印的访问 URL 会被浏览器/HTTP 解析为截断的 token（`&`/`#` 被当分隔符、`+` 被当空格），自动打开页面后鉴权失败且用户难以复制完整令牌。
- 先红：新增 `url_token_percent_encodes_reserved_characters`，旧实现得到 `...?token=a b&c=d#e+f/g?h%i中`（期望百分号编码 URL）。

## What Changes

- `access.rs` 新增 `encode_query_component`（仅保留 RFC 3986 unreserved `A-Za-z0-9-._~`，其余字节 `%XX` 大写十六进制），`url_with_token` 对令牌编码后再拼查询串；简单字母数字令牌输出保持不变。
- 测试覆盖空格、`&`/`=`/`#`/`+`/`/`/`?`/`%` 与非 ASCII 中文，以及已有查询参数时使用 `&token=`。

## Capabilities

### Modified Capabilities

- `local-access-security`：带 token 的访问 URL 必须对 token 查询值做 URL 百分号编码，使浏览器解码后还原原始令牌。

## Impact

- 本地宿主：`crates/loglayer-local/src/access.rs`
- 前端/协议无变化、不改版本号。
