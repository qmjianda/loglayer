# Spec Delta

## ADDED Requirements

### Requirement: 窗口与范围读取请求有界

RPC `read_visible_lines` 的单次行数 MUST 钳制在 2,000 行以内（负值按 0 处理）；RPC `get_search_matches_range` 的单次返回匹配数 MUST 钳制在 10,000 条以内，`start_rank` 超范围/转换溢出 MUST 安全返回空或尾部分页而不是回绕/无界分配；正常可见窗口与分页请求语义保持不变。

#### Scenario: 超大可见行窗口被钳制

- **WHEN** 打开 12,000 行文件并发送 `read_visible_lines { startLine: 0, count: 1_000_000 }`
- **THEN** 响应行数不超过 2,000 行
- **AND** 正常 `count: 3` 请求仍返回完整 3 行

#### Scenario: 超大搜索匹配范围被钳制

- **WHEN** 文件有 12,000 行搜索匹配并发送 `get_search_matches_range { startRank: 0, count: 1_000_000 }`
- **THEN** 响应 `ranks` 长度为 10,000
- **AND** 首项仍为第 0 个匹配的物理行号

#### Scenario: 溢出起止安全处理

- **WHEN** 请求的 `start_rank` 超过可用匹配数或无法表示为 `usize`
- **THEN** 返回空列表而不是 panic 或回绕读取
