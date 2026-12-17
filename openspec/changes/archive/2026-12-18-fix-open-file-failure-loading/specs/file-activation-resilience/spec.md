# Spec Delta

## ADDED Requirements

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
