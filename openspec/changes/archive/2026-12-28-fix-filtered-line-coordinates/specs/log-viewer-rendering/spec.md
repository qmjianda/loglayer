# log-viewer-rendering Delta

## ADDED Requirements

### Requirement: 过滤视图下行号坐标以物理行号对外并双向换算

系统 SHALL 将物理行号作为行号导航（跳转到行、状态栏当前行、跳转框预填与范围上限）的对外坐标，内部定位使用过滤后的可视行索引；后端 MUST 提供与 `physicalToVisualIndex` 对称的 `visualToPhysicalIndex` 映射，使前端能把当前高亮的可视行解析回物理行号。无过滤时物理行号与可视索引一一对应（1-based 行号 = 索引 + 1）；越界或文件未打开的可视索引映射 MUST 返回 `-1`。

#### Scenario: 过滤视图下按物理行号跳转

- **WHEN** 1000 行文件经 FILTER 过滤后仅剩 5 条可见行（如物理行 1、101、201、301、401），用户在跳转行输入物理行号 301
- **THEN** 跳转框范围上限为 1000（物理原始行数），不将 301 判为越界
- **AND** 前端经 `physicalToVisualIndex(300)` 得到可视索引 3 后滚动并高亮过滤视图第 4 条（物理行 301）
- **AND** 输入超过 1000 或小于 1 的行号仍显示范围错误并阻止跳转

#### Scenario: 状态栏当前行与跳转框预填显示物理行号

- **WHEN** 过滤视图下高亮过滤结果第 2 条（物理行 101，可视索引 1）并打开跳转框
- **THEN** 状态栏显示“行 101”，跳转框预填 101 并全选
- **AND** 直接按 Enter 仍定位到同一物理行（换算后可视索引 1）

#### Scenario: 过滤位图与逆映射一致

- **WHEN** 宿主会话应用 FILTER 图层后对任意可见物理行调用 `physicalToVisualIndex` 得到 `v`，再对 `v` 调用 `visualToPhysicalIndex`
- **THEN** 返回原物理行号；对等于可见行数的越界可视索引返回 `-1`
- **AND** 无过滤视图下 `visualToPhysicalIndex(i)` 返回 `i`，文件不存在返回 `-1`
