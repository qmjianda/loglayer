# Spec Delta

## ADDED Requirements

### Requirement: 工作区读取接口无写盘与上下文副作用

`get_workspace_state`、`get_workspace_files`、`load_workspace_config` 等只读工作区接口对健康文档的读取 MUST 只读取/缓存内存文档，不得创建 `.loglayer` 目录或 `workspace.json`、不得重写已有健康文档、不得轮换/生成备份文件；带 `folder_path` 读取 MUST NOT 修改全局当前工作区上下文。缺失工作区/缺失文档返回安全默认值；损坏/旧/未来 schema 文档的隔离、备份恢复与清洗写回 MUST 保持既有恢复语义；写接口（`put_workspace_state`/`put_workspace_files`/`remove_workspace_file`/`save_workspace_config`）保持原有持久化与备份轮换行为。

#### Scenario: 读取缺失工作区不落盘

- **WHEN** 对尚未创建 `.loglayer` 的工作区目录调用 `get_workspace_state("missing", Some(root))`
- **THEN** 返回空字符串
- **AND** 不创建 `.loglayer/workspace.json`，不改变当前 `workspace_dir`

#### Scenario: 读取已有文档不改写不生成备份

- **WHEN** 已通过写接口生成 `workspace.json`（尚无备份文件），随后调用 `get_workspace_state` / `get_workspace_files` / `load_workspace_config`
- **THEN** `workspace.json` 字节保持不变
- **AND** 不生成 `workspace.bak.json`

#### Scenario: 只读模式读取不产生持久化副作用

- **WHEN** 只读模式下调用上述读取接口
- **THEN** 不产生任何磁盘写入或文件重命名
