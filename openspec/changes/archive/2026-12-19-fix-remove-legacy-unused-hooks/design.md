# Design

## Context

DOM 虚拟滚动重构后，Canvas 渲染与旧选择/右键/拖拽 hooks 已被 LogViewer 内联 DOM 实现与 `useGlobalDrag` 替代；`useFileState`/`useLoadingState` 已被 `useFileWatch` 与 `useFileManagement` 的 loading 集合替代。全仓扫描确认这些模块仅被 `hooks/index.ts` 或 `hooks/logViewer.ts` 的废弃 barrel 引用，没有任何组件/真实 hook 导入。

## Decisions

- 直接删除死文件而非保留 deprecated 壳：项目无对外 npm 包 API 承诺，保留只会让后续误用旧实现（其中含定时器/监听器泄漏路径）。
- 保留 `useRemotePathPicker.ts`（App.tsx 经 barrel 使用），仅移除确认无引用的模块。
- 用源码契约测试锁定：文件不存在 + barrel 不导出 + 生产源码不引用旧名称，防止历史实现回流；测试文件本身不参与扫描。

## Risks

- 低风险：全量 tsc/vitest/build 与相关 e2e 验证无断链。
