# Tasks

## 1. 验收测试（先红）

- [x] 1.1 打开目录返回 False 且不切换工作区/不创建 .loglayer（修复前失败 → 红）。
- [x] 1.2 空路径（cwd 目录）同样无副作用。
- [x] 1.3 非法编码失败同样不切换工作区。

## 2. 实现

- [x] 2.1 isfile 校验 + 常规文件成功解析编码后再切换工作区/缓存。

## 3. 验证

- [x] 3.1 目标 pytest、全量 pytest、ruff 通过。
- [x] 3.2 tsc、lint、format:check、build 通过。
- [x] 3.3 相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-open-file-invalid-path-side-effects --strict` 通过并归档。
