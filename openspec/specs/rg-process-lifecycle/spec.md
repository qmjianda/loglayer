# rg-process-lifecycle Specification

## Purpose
TBD - created by archiving change rg-process-lifecycle. Update Purpose after archive.

## Requirements

### Requirement: 统一的 rg 进程生命周期

系统 SHALL 通过 `RgProcess`（单进程）与 `RgProcessChain`（管线链）管理所有 ripgrep 子进程，统一 spawn、stdout 流式读取、stderr、超时、退出码、取消与清理。调用方 MUST 保留自己的流式解析循环，不得要求逐行回调。

#### Scenario: 单进程退出码

- **WHEN** rg 以 0 或 1 退出
- **THEN** 视为正常（1 = 无匹配）
- **WHEN** rg 以 2 等错误码退出
- **THEN** 抛出 `RipgrepError`，消息包含 stderr 摘要

#### Scenario: 管线 SIGPIPE

- **WHEN** 管线中下游提前关闭 stdout，导致上游以 `-13` 或 `141` 退出
- **THEN** 视为正常 SIGPIPE，不误报为 rg 参数/正则错误

#### Scenario: 取消与超时

- **WHEN** 调用方取消或进程在超时内未退出
- **THEN** 进程被 terminate/kill 并 wait 回收
- **AND** 不残留孤儿进程

#### Scenario: bounded input

- **WHEN** 使用 `BoundedInput` 作为 rg 的 stdin
- **THEN** 结束时 feeder 线程被 join
- **AND** feeder 读取错误向上抛出，不被吞掉

#### Scenario: 链式清理

- **WHEN** 链中任一进程失败或超时
- **THEN** 先等待下游进程，再检查上游退出码
- **AND** 所有进程被回收，错误信息包含 stderr 摘要
