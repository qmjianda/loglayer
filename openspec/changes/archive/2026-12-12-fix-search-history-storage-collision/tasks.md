# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `frontend/src/hooks/useSearchHistory.test.ts`：字符串数组迁移为对象、缺失 config 补齐、畸形 JSON 回退空历史、合法对象保持。
- [x] 1.2 `frontend/src/components/SearchPanel.test.tsx`：预置旧版字符串历史后渲染并聚焦，断言历史项可见且无未捕获异常。
- [x] 1.3 `frontend/src/hooks/useSearch.test.ts`：提交搜索词后 `loglayer_search_history` 仍为对象格式且已有条目不被覆盖。
- [x] 1.4 运行上述测试确认失败（红）。

## 2. 统一搜索历史数据所有者

- [x] 2.1 `useSearch.ts`：删除字符串历史常量、读写函数、state、返回字段与搜索提交时的写入逻辑；`setSearchQuery` 只更新 per-tab 搜索状态。
- [x] 2.2 确认 `UseSearchReturn` 删除 `searchHistory` / `clearSearchHistory` / `removeFromSearchHistory` 后无编译错误。
- [x] 2.3 搜索历史读写迁移到 `utils/storage.ts` 的 `STORAGE_KEYS.searchHistory` 与安全读写函数，禁止 second writer。

## 3. 读取边界规范化与迁移

- [x] 3.1 `useSearchHistory.ts`：新增历史条目规范化函数，支持字符串迁移、config 默认值、非法字段过滤、非数组/畸形 JSON 容错。
- [x] 3.2 加载时写回规范化结果，保证后续读取格式稳定。
- [x] 3.3 `getHistoryLimit` 对 `loglayer_settings.searchHistoryLimit` 做数值校验并限制在 1–200，非法值回退默认 50，避免 `slice(0, "abc")` 清空历史。

## 4. 验证

- [x] 4.1 `npx vitest run frontend/src/hooks/useSearchHistory.test.ts frontend/src/hooks/useSearch.test.ts frontend/src/components/SearchPanel.test.tsx`
- [x] 4.2 `npx tsc --noEmit`
- [x] 4.3 `npm run lint`（error=0）
- [x] 4.4 `npm run format:check`
- [x] 4.5 构建前端并在浏览器用旧格式 localStorage 验证搜索历史展开不再黑屏。
- [x] 4.6 `openspec-cn validate 2026-12-12-fix-search-history-storage-collision --strict`
