# app-orchestration-structure 能力规范

## Purpose

定义 `frontend/src/App.tsx` 编排层的结构约束：App.tsx 保持瘦身（仅 hooks 调用、信号绑定、UI 状态与顶层 return），内聚布局 JSX 归属 `components/layout/` 专用组件，可复用的文件操作编排归属 `hooks/useFileActions.ts`，以提升可维护性与可测试性。

## Requirements

### Requirement: App.tsx 编排层瘦身

系统 SHALL 将 `frontend/src/App.tsx` 从超过 1,000 行瘦身为编排层：只保留 hooks 调用、信号绑定、UI 状态与顶层 return；布局 JSX 与可复用的操作编排归属各自专用文件。

#### Scenario: App.tsx 行数受控

- **WHEN** 完成拆分后统计 `frontend/src/App.tsx` 行数
- **THEN** 行数低于 900 行（从 1,190 行拆分，提取布局/命令/文件操作编排后）
- **AND** 文件仅包含 hooks 调用、状态声明、信号回调绑定与顶层 return

#### Scenario: 行为保持不变

- **WHEN** 拆分完成后运行现有前端测试与 e2e
- **THEN** 全部通过（无断言修改）
- **AND** 无任何交互逻辑改动

### Requirement: 布局 JSX 归属专用组件

系统 SHALL 将 App.tsx 中的内聚布局 JSX（侧栏视图切换区、右侧检视区）提取到 `frontend/src/components/layout/` 下的专用组件，各组件通过 props 接收数据与回调。

#### Scenario: 布局组件可独立渲染

- **WHEN** 导入 `components/layout/` 下的布局组件并传入 props
- **THEN** 组件可独立渲染且不直接依赖 App 内部状态
- **AND** 组件通过 props 契约接收数据（activeFile/layers 等）与回调（onOpen/onLayerRemove 等）

#### Scenario: 布局组件有冒烟测试

- **WHEN** 运行布局组件测试
- **THEN** 至少一个布局组件（如侧栏视图区或检视区）有渲染冒烟测试
- **AND** 测试验证组件在给定 props 下可挂载渲染

### Requirement: 文件操作编排归属 hooks

系统 SHALL 将 App.tsx 中可复用的文件操作编排（统一打开、编辑器内打开、激活加载）提取到 `frontend/src/hooks/useFileActions.ts`，跨组件依赖（dock 实例、文件列表、激活回调）作为参数传入。

#### Scenario: 文件操作钩子可复用

- **WHEN** `useFileActions` 被 App.tsx 调用并传入依赖
- **THEN** 返回 handleOpen/openFileInEditor/handleFileActivateWithLoad 等函数
- **AND** 函数行为与提取前一致（dock 面板创建/激活、统一打开流程不变）

### Requirement: fileLoaded 信号处理保持纯状态更新

系统 SHALL 将 `fileLoaded` 信号引发的文件列表变更实现为纯状态更新；模块级缓存写入、激活文件、书签缓存失效等副作用 MUST 在状态更新器之外执行，且每个被接受的信号只执行一次。

#### Scenario: StrictMode 双调用不重复副作用

- **WHEN** React StrictMode 重放 `setFiles` 的状态更新器
- **THEN** 文件列表只产生一次预期变更
- **AND** bridged count 写入、文件激活、书签缓存失效不因更新器重放而重复执行

#### Scenario: 关闭文件的迟到信号被忽略

- **WHEN** 文件已关闭（`wasOpen === false`）后收到该文件的 `fileLoaded` 信号
- **THEN** 文件列表保持不变
- **AND** 不写入该文件的 bridged count
- **AND** 不把该文件设为激活文件

#### Scenario: CLI 文件不在列表时仍可加入

- **WHEN** `fileId` 以 `cli-` 开头且不在当前文件列表
- **THEN** 文件被加入列表
- **AND** 该文件成为激活文件
- **AND** bridged count 被写入

#### Scenario: 已有打开文件更新元数据

- **WHEN** `fileLoaded` 对应一个已打开（`wasOpen !== false`）的文件
- **THEN** 该文件的 `lineCount`、`rawCount`、`size` 与 `path` 被更新
- **AND** 文件列表顺序保持不变

### Requirement: 重新打开的 fileLoaded 不得被关闭守卫丢弃

系统 SHALL 区分“已关闭文件的迟到信号”与“正在重新打开的文件”。当文件正在打开（已调用后端 `openFile`）时，即使 React 尚未提交 `wasOpen=true`，到达的 `fileLoaded` MUST 被接受并合并。

#### Scenario: 重新打开关闭文件

- **WHEN** 文件当前 `wasOpen === false`
- **AND** 用户触发重新打开，`openFile` 已发起
- **AND** `fileLoaded` 在 `wasOpen=true` 提交前到达
- **THEN** 文件元数据被更新
- **AND** bridged count 被写入
- **AND** 文件成为激活文件

#### Scenario: 新建文件的状态提交前收到信号

- **WHEN** `addNewFiles` 已把新文件加入列表并调用 `openFile`
- **AND** `fileLoaded` 在列表状态提交前到达
- **THEN** 文件被接受，不因“未知非 CLI 文件”被忽略
- **AND** 不产生重复条目

#### Scenario: 显式关闭后的迟到信号仍被忽略

- **WHEN** 文件已关闭且没有新的打开请求
- **AND** 收到该文件的迟到 `fileLoaded`
- **THEN** 文件列表与 bridged count 保持不变
- **AND** 不把该文件设为激活文件
