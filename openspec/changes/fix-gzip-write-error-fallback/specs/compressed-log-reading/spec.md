# Spec Delta

## ADDED Requirements

### Requirement: gzip 解压区分损坏数据与输出写入失败

gzip 解压到受管缓存时 MUST 区分解码读取失败与目标文件写入失败：解码器读取/解压失败（损坏、截断或非法成员）MUST 返回 `InvalidData` 且不回退；输出文件 `write`/`flush` 失败（如工作区磁盘满 `ENOSPC`、配额或其它 I/O 错误）MUST 保留 `Io` 错误分类，使 `materialize_gzip` 能按工作区不可写策略回退到系统临时目录解压。

#### Scenario: 输出写入失败触发临时目录回退分类

- **WHEN** 解码合法 gzip 时目标 writer 返回写入 I/O 错误
- **THEN** 复制函数返回 `CoreError::Io` 而非 `InvalidData("invalid gzip")`

#### Scenario: 损坏 gzip 仍为无效数据

- **WHEN** 对非 gzip 字节流/损坏成员执行解压复制
- **THEN** 返回 `CoreError::InvalidData` 且不触发临时目录回退
