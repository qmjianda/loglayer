# Tasks

## 1. 搜索正确性

- [x] 1.1 修复 `compute_search_matches` 的 rg 参数顺序与错误上报
- [x] 1.2 移除 SearchPanel 隐式 SQL 转换，保留字面查询
- [x] 1.3 修复 SearchPanel 计数语义与 `findNextSearchMatch` rank 0 定位
- [x] 1.4 添加 regex/literal/counter 回归测试

## 2. per-tab 搜索

- [x] 2.1 SearchPanel 同步 externalQuery，effect 只响应输入
- [x] 2.2 添加 tab 切换不串写查询测试

## 3. 搜索结果批量页

- [x] 3.1 后端新增 `get_search_results_page` 与 API
- [x] 3.2 前端 SearchResultsPanel 改用批量页，隐藏行不可跳转
- [x] 3.3 添加稀疏/隐藏/分页测试

## 4. 大文件 watch 增量

- [x] 4.1 BoundedInput 支持 start；PipelineWorker/search 支持 line_base
- [x] 4.2 `_refresh_watched_file` 追加增量合并，非追加回退全量
- [x] 4.3 stats 流式扫描 + 追加增量合并
- [x] 4.4 添加增量 vs 全量一致性、stats 不重扫、截断回退测试

## 5. 导出与查看器状态

- [x] 5.1 watch 下导出改用 read_bytes
- [x] 5.2 空文件/无可见行状态与切文件行号清理
- [x] 5.3 禁用自动换行设置避免重叠
- [x] 5.4 添加导出 watch、空状态、自动换行安全测试

## 6. 工作区与分屏

- [x] 6.1 basename 尾斜杠与 `.loglayer` 过滤
- [x] 6.2 工作区搜索取消/重复提交保护、过滤文件定位
- [x] 6.3 分屏 onDidActiveGroupChange 同步
- [x] 6.4 添加路径、取消、分屏测试

## 7. 全量验证

- [x] 7.1 `python3 -m pytest`
- [x] 7.2 `npx tsc --noEmit` + `npm run lint` + `ruff check backend tests`
- [x] 7.3 e2e light 已执行：51 passed；4 个既有 stale inspector selector（处理层/预设/统计）识别为独立遗留问题
