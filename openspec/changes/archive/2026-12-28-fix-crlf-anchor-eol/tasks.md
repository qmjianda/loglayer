# Tasks

## 1. 复现（红）

- [x] 1.1 `anchor.rs`：CRLF 行引文/头部插入、重复行上下文消歧、空行 CRLF⇄LF、旧持久化含尾 CR 锚点、UTF-16 CRLF 归一化用例在旧实现先红（5 failed）。
- [x] 1.2 `host.rs`：CRLF 书签端到端归一化用例在旧实现先红（引文含 `\r`）。

## 2. 实现

- [x] 2.1 核心 `anchor_for_line` 按 `line_content_bytes` 裁剪行尾 CR；宿主 `Session::anchor_for_line`/`bookmarks_dto` 委托核心实现并删除重复创建。
- [x] 2.2 `resolve_anchor` 引文去尾 CR（兼容旧锚点）、上下文 EOL 归一化比较、空行锚点跨 EOL 变体搜索（O(上下文) 内存）。

## 3. 验证

- [x] 3.1 目标测试先红后绿：核心 anchor 13 passed；宿主 bookmark 11 passed（含新增端到端用例）。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`perf_gate` 通过。
- [x] 3.3 `openspec-cn validate fix-crlf-anchor-eol --strict` 通过并归档主规范。
- [x] 3.4 推送分支、PR CI 与 light E2E 全绿后合并。
