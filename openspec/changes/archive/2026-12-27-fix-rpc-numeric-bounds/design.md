# Design

- **统一边界语义**：范围/分页请求中 `start_rank < 0` 或 `count <= 0` 一律返回空结果（与 `read_visible_lines` 负 count 按 0 处理的既有有界原则一致）；`start_rank >= matches.count()` 立即返回空，不依赖迭代器跳过。
- **O(take) 实现**：`GetSearchMatchesRange` 不再 `iter().skip(start).take(take)`，而是对 `[start_rank, start_rank + take)` 逐个 `LineBitmap::select(rank)`，复杂度仅与返回条数相关；`u64` 加法使用 `checked_add`。
- **溢出饱和**：`SetCacheConfig` 容量用 `saturating_mul(1024 * 1024)`，保留正常值语义；`ReadVisibleLines` 使用 `usize::try_from` 避免 32 位平台截断。
- **共享防线**：`Session::search_results_page` 在领域方法内部校验非正参数与上限，RPC 调用方天然安全；`GetSearchMatchesRange` 直接操作位图 rank，不经过 `usize` 转换。
