# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `encoding::tests::detects_cjk_encodings_across_long_and_short_samples`；初始失败：Shift_JIS 长样本 → `gbk`；随后探测中 Big5 短样本 → `euc-jp`、GB18030 → `gbk`。

## 2. 实现

- [x] 2.1 脚本感知 `cjk_sample_score`（Han/全角标点/假名小假名语法/常见谚文；半角不占优）。
- [x] 2.2 扩展 `euc-jp/shift_jis` 猜测分支按评分纠正任意候选。
- [x] 2.3 `has_gb18030_four_byte_sequence` + 各返回路径升级 `gbk` → `gb18030`。

## 3. 验证

- [x] 3.1 新测试与既有编码检测/解码测试转绿。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
