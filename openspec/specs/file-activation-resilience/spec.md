# file-activation-resilience Specification

## Purpose

`openFileInEditor` 先激活/加载文件再检查 dockview API；dock 未就绪时仍打开后端会话，可用时激活已有面板或创建新面板，且只调用一次文件激活。

## Requirements

### Requirement: 文件激活不依赖 dockview 就绪

`openFileInEditor` SHALL 先调用 `handleFileActivate(fileId)` 再检查 dockview API；API 不可用时 MUST 仍激活/加载文件，只跳过面板创建。API 可用时 MUST 激活已有面板或创建新面板，且 `handleFileActivate` 只调用一次。

#### Scenario: dock 未就绪

- **WHEN** dockApiRef.current 为 null，调用 openFileInEditor
- **THEN** handleFileActivate 被调用，文件开始加载

#### Scenario: dock 可用

- **WHEN** dockApiRef.current 提供 panels/addPanel
- **THEN** 已有面板被激活或新增面板，handleFileActivate 恰好调用一次
