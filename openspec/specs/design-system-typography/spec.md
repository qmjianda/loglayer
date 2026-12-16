# design-system-typography Specification

## Purpose

约定 LogLayer 前端界面的最小可读字号与中文字体回退栈，避免高密度界面使用过小文字影响中文可读性。

## Requirements

### Requirement: 界面硬编码字号不低于 11px

前端非测试源码中的任意字号工具类 `text-[Npx]` SHALL 满足 N >= 11；原有的 8px、9px、10px 辅助文字 SHALL 统一提升到 11px 以上，不得存在小于 11px 的硬编码字号。

#### Scenario: 扫描源码无过小字号

- **WHEN** 扫描 `frontend/src` 非测试 `.ts/.tsx` 源码中的所有 `text-[Npx]` 工具类
- **THEN** 所有 N 均不小于 11，且不存在 `text-[8px]`、`text-[9px]`、`text-[10px]`

#### Scenario: 微标签使用 11px 档

- **WHEN** 组件使用升级后的微标签字号
- **THEN** 对应类为 `text-[11px]`，与原 11px 常规标签的 `text-[12px]` 形成可区分层级

### Requirement: 中文界面字体栈包含中文回退字体

全局页面基础字体栈 SHALL 在拉丁系统字体之后包含中文回退字体 `PingFang SC`、`Microsoft YaHei`、`Noto Sans SC`，保证 macOS / Windows / Linux 中文界面均使用合适字形。

#### Scenario: 全局字体栈包含中文回退

- **WHEN** 读取 `frontend/src/index.css` 的 `body, html` 字体声明
- **THEN** `font-family` 包含 `PingFang SC`、`Microsoft YaHei` 与 `Noto Sans SC`
