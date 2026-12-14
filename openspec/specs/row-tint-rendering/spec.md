# row-tint-rendering Specification

## Purpose

约定行背景图层（ROWTINT）的匹配与不透明度渲染语义：以半透明 `rgba` 行背景呈现，默认 20%，并对非法配置安全降级。

## Requirements

### Requirement: 行背景图层按不透明度渲染

ROWTINT 渲染器 SHALL 在匹配行时输出带透明度的行背景色：读取 `config.opacity`（缺省按 schema 默认 20），将 `#rgb`/`#rrggbb` 颜色转换为 `rgba(r, g, b, alpha)`，不得输出忽略透明度的纯色背景。

#### Scenario: 默认不透明度 20%

- **WHEN** 匹配行且配置为 `query="ERROR"`、`color="#00ff00"`、未提供 `opacity`
- **THEN** `rowStyle.backgroundColor` MUST 为 `rgba(0, 255, 0, 0.2)`

#### Scenario: 显式不透明度生效

- **WHEN** 配置 `opacity=45` 且颜色为 `#ff0000`
- **THEN** `rowStyle.backgroundColor` MUST 为 `rgba(255, 0, 0, 0.45)`
- **AND** 更改 `opacity` MUST 改变输出的 alpha 值

#### Scenario: 不透明度边界与容错

- **WHEN** `opacity` 为数字字符串 `"30"`
- **THEN** 按 `0.3` 输出
- **WHEN** `opacity` 大于 100 或小于 0
- **THEN** 分别夹取为 1 与 0
- **AND** 非数字/缺失 `opacity` 回退为默认 20

#### Scenario: 非 hex 颜色与不匹配行

- **WHEN** 颜色不是 3/6 位十六进制（如 `rgb(1, 2, 3)`）
- **THEN** 保留原色作为 `backgroundColor`，不得抛错
- **WHEN** 行不匹配或 `query` 为空
- **THEN** 返回空 `rowStyle`
