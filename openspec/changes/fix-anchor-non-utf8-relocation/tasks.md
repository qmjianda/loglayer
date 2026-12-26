# Tasks

## 1. 复现（红）

- [x] 1.1 新增核心测试 `non_utf8_anchor_relocates_using_raw_quote_and_context`；初始失败：非法 UTF-8 引文插入头部后返回 `Dangling`（期望 `Relocated`）。

## 2. 实现

- [x] 2.1 `AnchorRecord` 增加原始引文/上下文字节；`anchor_for_range` 保存原始切片；`resolve_anchor` 使用原始字节搜索与上下文评分（旧锚点回退文本字节）。
- [x] 2.2 `ContentAnchor` 增加可选原始字节十六进制字段（非 UTF-8 才写，旧 JSON 兼容）；宿主映射编解码；重新生成前端协议类型。
- [x] 2.3 新增宿主 GBK 书签重定位/重启持久化测试。

## 3. 验证

- [x] 3.1 核心测试与宿主 GBK 测试通过。
- [ ] 3.2 `cargo test --workspace`、`cargo check --workspace`、`perf_gate`、`npm run protocol:check`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
