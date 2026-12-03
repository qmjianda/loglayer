# workspace-search

## ADDED Requirements

### Requirement: 工作区搜索请求控制

系统 SHALL 取消上一次未完成的工作区搜索，并在加载中忽略重复 Enter 提交；结果点击在文件存在过滤层时 SHALL 通过 physical→visual 转换定位。

#### Scenario: 重复提交

- **WHEN** 搜索加载中用户再次按 Enter
- **THEN** 不发起第二个并发请求

#### Scenario: 取消旧请求

- **WHEN** 新搜索开始时旧搜索仍在途
- **THEN** 旧请求被 abort，旧响应不覆盖新结果

#### Scenario: 过滤文件定位

- **WHEN** 工作区结果指向一个启用了过滤层的已打开文件
- **THEN** 点击后定位到该 physical 行对应的可见位置
