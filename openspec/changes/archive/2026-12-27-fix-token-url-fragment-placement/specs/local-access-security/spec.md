# Spec Delta

## ADDED Requirements

### Requirement: 访问 URL 令牌查询参数位于 fragment 之前

拼接带令牌的访问 URL 时，token MUST 作为查询参数插入到 `#fragment` 之前（已有查询参数用 `&` 连接，无查询参数用 `?` 连接），并对令牌值做百分号编码；不得把 token 追加到 fragment 之后导致浏览器请求不携带凭据。

#### Scenario: 已有查询参数与 fragment

- **WHEN** 调用 `url_with_token("http://localhost:3000/?foo=1#frag", "abc")`
- **THEN** 结果为 `http://localhost:3000/?foo=1&token=abc#frag`

#### Scenario: 仅 fragment

- **WHEN** 调用 `url_with_token("http://localhost:3000/#frag", "abc")`
- **THEN** 结果为 `http://localhost:3000/?token=abc#frag`
