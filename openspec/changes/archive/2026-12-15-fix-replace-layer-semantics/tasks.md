# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `tests/unit/test_replace_layer.py`：默认字面量匹配、regex 模式、`$1`/`${1}`/`$0`/`$$` 引用、区分大小写、整词匹配、特殊字符字面量、非法正则/空 find 返回原行；先运行确认失败（红）。

## 2. 实现

- [x] 2.1 `ReplaceLayer` 按 `find_regex`/`find_caseSensitive`/`find_wholeWord` 编译正则，字面量模式 `re.escape`，整词用 `(?<!\w)(?:...)(?!\w)`。
- [x] 2.2 替换串转换 `$N`/`${N}`/`$0`/`$$` 为 Python `re.sub` 引用语法，保留 `\1`/`\g<1>`。
- [x] 2.3 异常/空配置安全回退原行；更新 README 与帮助页说明。

## 3. 验证与收尾

- [x] 3.1 相关单测转绿，`python3 -m pytest -q` 全绿
- [x] 3.2 `ruff check backend tests tools`
- [x] 3.3 `openspec-cn validate fix-replace-layer-semantics --strict` 并归档
