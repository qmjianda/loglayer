# Spec Delta

## ADDED Requirements

### Requirement: 索引完成信号期间关闭文件不影响快照写回

索引完成后进入收尾阶段时，系统 MUST 在发出 `fileLoaded` 信号之前捕获当前工作区 cache、行偏移与文件内容快照哈希；即使 `fileLoaded` 回调或并发 `close_file` 关闭会话，MUST 不再因 mmap/handle 已释放而跳过缓存写回或访问已关闭资源。

#### Scenario: fileLoaded 回调中立即关闭文件

- **WHEN** 文件索引完成，订阅者在 `fileLoaded` 回调内同步调用 `close_file`
- **THEN** 后台缓存写回仍使用已捕获快照 hash/size/cache 完成
- **AND** 对应工作区 cache 出现该文件索引条目
- **AND** 不输出写缓存错误或访问无效 mmap
