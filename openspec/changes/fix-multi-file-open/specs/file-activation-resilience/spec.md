# Spec Delta

## ADDED Requirements

### Requirement: 多文件批量新增时全部文件发起打开并进入 loading

通过文件多选、文件夹上传、多文件拖拽或原生多选调用 `addNewFiles` 一次加入多个 `wasOpen` 文件时，系统 MUST 为每个新增文件发起后端 `open_file`（使用各自 fileId/path/encoding）并全部加入 `loadingFileIds` / 内部打开中标记，MUST NOT 只打开第一个文件；`autoActivateFirst=true` 时仅将第一个文件设为激活文件，其余文件在后台打开。每个文件 MUST 独立处理结果：普通失败仅清理该文件自身 loading 并记录日志，不影响其余文件；非法日志检查结果 MUST 从文件列表移除该条并使对应首个文件激活恢复原值，不抢占其他激活文件。

#### Scenario: 多文件选择全部发起打开

- **WHEN** `addNewFiles` 收到 `a.log`、`b.log`、`c.log` 三个路径且 `autoActivateFirst=true`
- **THEN** 对三个 fileId 分别调用一次 `open_file`
- **AND** 三个文件全部进入 `loadingFileIds`，`activeFileId` 为 `a.log`

#### Scenario: 非首个文件普通失败隔离

- **WHEN** 三个文件批量打开且第二个文件 `open_file` 返回失败
- **THEN** 第二个文件从 `loadingFileIds` 移除并记录错误
- **AND** 第一个与第三个文件仍在 `loadingFileIds` 中，激活文件保持第一个
