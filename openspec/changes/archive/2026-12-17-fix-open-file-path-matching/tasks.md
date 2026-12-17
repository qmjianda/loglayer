# Tasks

## 1. 验收测试（先红）

- [x] 1.1 相同 basename 不同目录（/tmp/a/app.log vs /tmp/b/app.log）不视为同一文件，打开新文件。
- [x] 1.2 路径后缀重叠（/other/logs/app.log vs /logs/app.log）不误匹配。
- [x] 1.3 绝对路径完全相同命中已有文件并激活，不新增。
- [x] 1.4 遗留非绝对 CLI 路径（path='app.log'）仍可被绝对路径打开匹配；裸文件名 target 保持相对匹配。
- [x] 1.5 运行新增测试确认失败（红）。

## 2. 实现

- [x] 2.1 抽 `findExistingFileByPath` 纯函数并明确绝对/非绝对路径语义。
- [x] 2.2 `handleOpenFileByPath` 接入新匹配逻辑。

## 3. 验证

- [x] 3.1 目标 vitest、tsc、lint、format:check、build 全绿。
- [x] 3.2 全量 vitest、pytest、ruff 全绿。
- [x] 3.3 相关 e2e（文件打开/工作区搜索打开）通过。
- [x] 3.4 `openspec-cn validate fix-open-file-path-matching --strict` 通过并归档。
