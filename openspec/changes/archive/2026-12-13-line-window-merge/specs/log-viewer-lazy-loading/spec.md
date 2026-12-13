# log-viewer-lazy-loading Delta

## ADDED Requirements

### Requirement: 行窗口合并与裁剪统一

系统 SHALL 通过统一的纯函数合并行拉取结果并裁剪缓存：主预取与缺口补拉 MUST 共用同一实现。合并 MUST 跳过 null、按请求起点偏移写入；缓存超过上限时 MUST 淘汰远离本次请求中心的键。响应完整性判定 MUST 统一为“长度等于期望且无 null”。

#### Scenario: 主预取与缺口补拉合并一致

- **WHEN** 主预取与缺口补拉分别返回同一区间的行数据
- **THEN** 两者写入缓存的键值一致
- **AND** 已有缓存中不在本次响应的行保持不变

#### Scenario: null 不写入缓存

- **WHEN** 后端返回含 null 占位的行数组
- **THEN** null 对应键不写入缓存
- **AND** 非 null 行仍按 `start + idx` 正确对位

#### Scenario: 超上限按中心裁剪

- **WHEN** 合并后缓存条目数超过 `MAX_CACHED_LINES`
- **THEN** 删除与本次请求中心距离大于 `CACHE_CLEAR_DISTANCE` 的键
- **AND** 中心附近的行保留

#### Scenario: 短包或含 null 不标记已拉取

- **WHEN** 主预取响应长度小于期望或包含 null
- **THEN** 完整性判定为 false
- **AND** 不把该区间标记为已拉取，允许对账重试
