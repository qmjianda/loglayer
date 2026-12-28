# invalid-log-file-conversion Delta

## ADDED Requirements

### Requirement: 转换记录元数据读取不得跟随符号链接

打开派生日志并读取其来源追溯元数据（`<derived>.json` 转换记录）时，记录文件 MUST 为真实普通文件；若记录路径是指向外部 JSON 的符号链接或非普通文件，MUST 视为无元数据返回空，不得解析或暴露外部 JSON 内容。

#### Scenario: 转换记录为符号链接

- **WHEN** 派生文件 `converted-1-x.log` 旁的 `converted-1-x.log.json` 是指向外部合法转换记录 JSON 的符号链接
- **THEN** `converted_metadata_for` 返回 `None`
- **AND** 不读取/暴露外部 JSON 中的来源路径、哈希或记录路径
