# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `frontend/src/components/FilterBar.test.tsx`：无过滤条件时断言汇总条空态仍渲染（`data-empty="true"`），不再断言 `null`。
- [x] 1.2 `tests/e2e/test_analysis_workflow.py`：记录添加过滤前后的标签栏 `y` 坐标，断言纵向位移 < 1px；移除最后一个过滤条件后汇总条仍存在且为空态。
- [x] 1.3 `tests/e2e/` 新增多标签断言：打开两个文件后，非激活标签的关闭按钮无需 hover 即 `visible`，点击可关闭。
- [x] 1.4 新增 `frontend/src/components/LogViewer.staleFetch.test.tsx`：用可控 Promise 模拟旧请求晚于新请求返回，断言首屏保持新版本行内容。
- [x] 1.5 运行上述测试确认失败（红）。

## 2. 过滤条布局稳定

- [x] 2.1 `FilterBar.tsx`：移除“无过滤条件返回 null”，始终渲染固定高度（约 28px）汇总条；空态显示“无过滤条件”，设置 `data-empty`。
- [x] 2.2 `App.tsx`：有活动文件时渲染 `FilterBar`；无活动文件时不渲染，避免欢迎页出现空条。
- [x] 2.3 更新 `FilterBar.test.tsx` 使其通过。

## 3. 标签关闭按钮可见

- [x] 3.1 `EditorArea.tsx`：关闭按钮容器增加 `style={{ visibility: 'visible' }}`，保持 `onPointerDown` 阻止冒泡与 `api.close()` 行为不变。
- [x] 3.2 多标签 e2e 断言通过。

## 4. 过期行拉取响应丢弃

- [x] 4.1 `LogViewer.tsx`：新增 `dataVersionRef`，在 `updateTrigger`/`viewKey` 变化时递增并重置 `lastFetchRef`。
- [x] 4.2 主预取与缺口补拉在发起时捕获版本；响应/异常路径校验版本，过期响应不写入 `bridgedLines`、不推进 `lastFetchRef`。
- [x] 4.3 `LogViewer.staleFetch.test.tsx` 由红转绿。

## 5. 验证

- [x] 5.1 `npx tsc --noEmit`
- [x] 5.2 `npm run lint`（error=0）
- [x] 5.3 `npm run format:check`
- [x] 5.4 `npx vitest run frontend/src/components/FilterBar.test.tsx frontend/src/components/LogViewer.staleFetch.test.tsx`
- [x] 5.5 启动前后端，浏览器验证：添加/移除过滤条不位移、多标签 X 可见、41MB 大文件过滤后首屏立即刷新。
- [x] 5.6 `python3 -m pytest tests/unit/` / 相关 e2e（若环境允许）
- [x] 5.7 更新 OpenSpec 任务勾选并运行 `openspec-cn validate fix-editor-tab-filter-refresh --strict`
