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

### Requirement: 手动打开文件失败时清理 loading 状态

通过路径打开新文件或激活历史文件时，若 `openFile` 返回 `false` 或抛出异常，系统 SHALL 清理该文件的 `loadingFileIds` 与内部打开中标记，并记录错误日志；MUST NOT 让加载骨架/索引态永久停留。成功路径仍由 `fileLoaded` 信号完成加载收尾。

#### Scenario: 打开不存在的文件

- **WHEN** 用户选择路径调用 `handleOpenFileByPath` 且后端 `open_file` 返回 `false`
- **THEN** 该文件 id 从 `loadingFileIds` 移除
- **AND** 记录打开失败日志

#### Scenario: 打开请求网络异常

- **WHEN** `handleOpenFileByPath` 或 `handleFileActivate` 的 `openFile` Promise reject
- **THEN** 该文件 id 从 `loadingFileIds` 移除
- **AND** 内部打开中标记被清理，后续迟到信号不会误追加
