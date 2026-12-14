# Spec Delta

## ADDED Requirements

### Requirement: 运行时版本声明一致

README 与 AGENTS 中的 Node 版本要求 MUST 与 `package.json` 的 `engines`、`.nvmrc` 和 CI 矩阵一致，不得继续声明已不再验证的 Node 版本。

#### Scenario: Node 要求与工程配置一致

- **WHEN** 读者查看 README 的源码运行要求
- **THEN** Node 最低版本与 `package.json` engines 和 `.nvmrc` 一致
- **AND** 不出现 Node 18 或 Node 20 等已不再支持的版本声明

### Requirement: 文件监视描述与实现一致

README 与 AGENTS 描述文件监视行为时 MUST 反映当前的增量刷新能力：追加只分析新增行，截断/替换/轮转触发重建；不得保留“检测变化但不会自动重建索引”的过期表述。

#### Scenario: 英文 README 描述增量刷新

- **WHEN** 读者查看英文 README 的 File watching 能力
- **THEN** 描述说明追加内容会被增量索引
- **AND** 不再声称当前版本不会自动重建索引

#### Scenario: 轮询间隔与实现一致

- **WHEN** 读者查看文件监视轮询间隔
- **THEN** 文档中的间隔与前端实际轮询间隔一致

### Requirement: 内存限制描述准确

README 与 AGENTS 描述内存占用时 MUST 区分行偏移索引与完整行内容，不得声称应用会完整加载所有日志行。

#### Scenario: 限制说明只描述常驻索引

- **WHEN** 读者查看内存相关限制
- **THEN** 说明常驻内存主要来自行偏移索引
- **AND** 不出现“完整加载所有行”的表述
