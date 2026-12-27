# Proposal

## Why

`access.rs::url_with_token` 直接在 URL 末尾追加 `?token=`/`&token=`，未识别 `#fragment`：当访问地址含 fragment（如 `http://localhost:3000/?foo=1#frag`）时会生成 `...#frag&token=abc`，token 落入 fragment 内，浏览器不会将其作为查询参数发送到服务端，导致 401；旧 Python `url_with_token` 通过 `urlsplit/urlunsplit` 保证 token 在 `#` 之前。

先红：新增 `access::tests::url_token_is_inserted_before_fragment`，当前输出为 `http://localhost:3000/?foo=1#frag&token=abc`（期望 `...#foo=1&token=abc#frag`）。

## What Changes

- `url_with_token` 以第一个 `#` 拆分 base/fragment，在 base 上按是否已有 `?` 追加 `token=` 查询参数，再拼回 `#fragment`；保留既有百分号编码与无 fragment 行为。
- `url_with_token` 既有测试与新增 fragment 场景（已有查询参数、无查询参数）覆盖。

## Capabilities

### Modified Capabilities

- `local-access-security`：令牌 URL 在有 fragment 时仍将 token 作为查询参数置于 fragment 之前。

## Impact

- 本地宿主：`crates/loglayer-local/src/access.rs`
- 协议/前端无变化、不改版本号。
