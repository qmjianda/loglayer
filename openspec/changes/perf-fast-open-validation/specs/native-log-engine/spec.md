# Spec Delta

## ADDED Requirements

### Requirement: 合法 ASCII 日志的打开前校验与索引满足打开预算

打开文件/切换编码前的完整严格校验 MUST 以只读映射或固定大小分块扫描执行，不得把整文件拷贝入堆缓冲；对纯 ASCII 且无 NUL 的内容，校验/检查（无输出 writer）路径 MUST 以单趟向量化统计（换行/控制符，并检测非 ASCII/NUL 后回退通用严格路径）完成，且统计、预览与样本结果 MUST 与通用严格路径逐项一致。在参考环境 1.3GB 日志 fixture 上，完整严格校验与稀疏索引合计 MUST 满足 `native-log-engine` 的 0.5 秒打开预算；UTF-8 非 ASCII、UTF-16、GBK 与含非法字节/NUL 的文件继续走原有严格容错语义。

#### Scenario: 1.3GB ASCII 日志打开校验与索引合计达标

- **WHEN** 在参考环境（原生文件系统、预热页缓存）对 1.3GB / 约 2290 万行 ASCII 日志 fixture 执行 `validate_log_file` 与 `SourceFile::open`
- **THEN** 两者合计耗时不超过 0.5 秒（2026-12-27 实测约 433ms，优化前约 833ms）
- **AND** 校验返回 `status=valid`、`invalid_bytes=0`、`nul_count=0`

#### Scenario: ASCII 快速路径与通用严格路径一致

- **WHEN** 同一批 ASCII 内容（含制表/换行/回车/换页/ESC 与非法字节分块）分别走“无 writer 快速路径”和“有 writer 的通用路径”扫描
- **THEN** `invalid_bytes`/`nul_count`/`total_chars`/`control_count`/`preview`/`preview_truncated`/`output_bytes` 与样本（含行号）完全一致
- **AND** 任何非 ASCII 字节或 NUL 使快速路径返回失败并回退通用严格路径

#### Scenario: 堆内存保持有界

- **WHEN** 对 32MiB fixture 执行 `validate_log_file` / `inspect_log_file` / `convert_log_file_snapshot`
- **THEN** 每次操作峰值堆分配均低于 12MiB 预算（实测 validate/inspect 约 1.05MB、convert 约 3.15MB）
