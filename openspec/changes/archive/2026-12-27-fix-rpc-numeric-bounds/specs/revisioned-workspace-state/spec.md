# revisioned-workspace-state Delta

## MODIFIED Requirements

### Requirement: 窗口与范围读取请求有界

RPC `read_visible_lines` 的单次行数 MUST 钳制在 2,000 行以内（负值按 0 处理，超大 `u64` 在任意平台不得因 `usize` 截断而改变上限）；RPC `get_search_matches_range` 的单次返回匹配数 MUST 钳制在 10,000 条以内，`start_rank` 超范围 MUST 以 O(1) 判定并返回空列表而不是 panic、回绕或线性遍历全部匹配；RPC `get_search_results_page` 对 `start_rank < 0` 或 `count <= 0` MUST 返回空页，`count` 上限 200；缓存配置 `set_cache_config` 的容量字节换算 MUST 使用饱和乘法，极大 `cacheSizeMb` 不得触发整数溢出 panic。正常可见窗口与分页请求语义保持不变。

#### Scenario: 超大可见行窗口被钳制

- **WHEN** 打开 12,000 行文件并发送 `read_visible_lines { startLine: 0, count: 1_000_000 }` 或 `count: u64::MAX`
- **THEN** 响应行数不超过 2,000 行
- **AND** 正常 `count: 3` 请求仍返回完整 3 行

#### Scenario: 超大搜索匹配范围被钳制

- **WHEN** 文件有 12,000 行搜索匹配并发送 `get_search_matches_range { startRank: 0, count: 1_000_000 }`
- **THEN** 响应 `ranks` 长度为 10,000
- **AND** 首项仍为第 0 个匹配的物理行号

#### Scenario: 溢出起止安全处理

- **WHEN** 请求的 `start_rank` 超过可用匹配数或无法表示为 `usize`
- **THEN** 返回空列表而不是 panic 或回绕读取
- **AND** 该越界判定为 O(1)，不得线性遍历全部匹配
- **WHEN** 搜索匹配范围请求 `count` 为 0，或搜索分页请求 `count <= 0` / `start_rank < 0`
- **THEN** 分别返回空列表/空页而不是返回第一行或第一页
- **WHEN** 发送 `set_cache_config { cacheSizeMb: u64::MAX }`
- **THEN** 请求成功且容量按饱和值设置、不触发整数溢出 panic
- **AND** 宿主单写者 actor 继续响应后续 `ping` 等 RPC
