# log-viewer-scroll-ergonomics Specification

## Purpose
修复超大日志文件滚动到底时的裁剪/过滚空白与滚轮-拖动分叉，并提供可抓取的最小滚动条滑块、显式底部留白和 Ruler/滚动条独立布局。

## Requirements

### Requirement: 显式底部留白与稳定滚动范围

LogViewer SHALL 为可滚动文件在内容末尾追加显式底部留白（约半屏逻辑高度），并将其纳入统一的逻辑/物理滚动范围；渲染内容窗口 MUST NOT 通过溢出改变滚动容器的原生 `scrollHeight`。

#### Scenario: 滚轮滚到底不裁切最后一行

- **WHEN** 用户打开 22,919,353 行大文件并用滚轮滚动到底
- **THEN** 最后一行完整可见，底部保留约半屏留白
- **AND** 滚动过程中滚动容器 `scrollHeight` 保持等于虚拟总高度（不被内容层撑大）

#### Scenario: 拖动滚动条与滚轮一致

- **WHEN** 用户分别用滚轮和拖动纵向滚动条滚到底
- **THEN** 两者到达相同最大滚动位置，最后一行不被裁切
- **AND** 拖动不会产生额外动态空白或过滚

#### Scenario: 短文件无多余滚动

- **WHEN** 文件总高度不超过视口高度
- **THEN** 不追加底部留白、不显示可滚动区域

### Requirement: 滚动条人体工程学

LogViewer SHALL 在 Chromium/WebKit 中使用自绘纵向滚动条，滑块沿轨道方向最小长度为 44px，支持拖动与轨道点击，同时保留原生滚轮/触控板/键盘滚动；其他浏览器回退原生滚动条且不被 Ruler 遮挡。

#### Scenario: 大文件滑块保持可抓取

- **WHEN** 打开 22.9M 行大文件（缩放滚动高度 30M px）
- **THEN** 自绘纵向滚动条滑块高度至少 44px
- **AND** 拖动滑块可定位到文件中部/底部

#### Scenario: 轨道点击定位

- **WHEN** 用户点击纵向滚动条轨道空白处
- **THEN** 滑块中心跳到点击位置并更新日志滚动位置

### Requirement: Ruler 与滚动条/滚动条角部不重叠

Overview Ruler 和自绘纵向滚动条 SHALL 位于滚动容器右侧独立列，MUST NOT 覆盖原生滚动条或彼此重叠；滚动条 corner SHALL 使用主题背景色而非浏览器默认白色。

#### Scenario: 滚动条区域不被 Ruler 覆盖

- **WHEN** 日志视图显示 Overview Ruler 与纵向滚动条
- **THEN** Ruler 矩形与滚动条轨道/滑块矩形不相交
- **AND** 横向滚动条右端无白色方块

#### Scenario: 无标记时不显示第二条进度条

- **WHEN** 当前视图没有任何图层分布或书签标记
- **THEN** 不渲染空的 Overview Ruler 列及其滚动位置指示框
- **AND** 右侧只显示自绘纵向滚动条
