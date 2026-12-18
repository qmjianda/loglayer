# Tasks

## 1. 验收测试（先红）

- [x] 1.1 参数化覆盖非对象 search_json 与对象字段类型错误，断言返回 False 且会话 layers/search_config/实例保持不变（修复前 7 failed）。

## 2. 实现

- [x] 2.1 `_parse_incoming_search` 校验 search_json 形状与字段类型，并在同步提交前调用。

## 3. 验证

- [x] 3.1 目标 pytest、全量 pytest、ruff 通过。
- [x] 3.2 tsc、lint、format:check、build 通过。
- [x] 3.3 相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-search-json-payload-validation --strict` 通过并归档。
