# e2e-env-check Delta

## MODIFIED Requirements

### Requirement: 运行前环境自检

`npm run e2e`（及独立的 `npm run e2e:env`）必须先执行环境自检，检查基础命令（python3/node/npx）、node_modules、Playwright 包与 chromium 浏览器、大日志文件是否存在。

#### Scenario: 环境就绪报告

- **WHEN** 环境满足所有检查项（依赖齐备、内存充足、大日志存在或可生成）
- **THEN** 自检输出"就绪"并以退出码 0 结束
- **AND** 编排脚本继续执行测试

#### Scenario: 关键项缺失阻止运行

- **WHEN** 存在关键缺失（如无 playwright 包、无 chromium、内存 <3GB）
- **THEN** 自检输出缺失项并以退出码 2 结束
- **AND** `npm run e2e` 中止并提示"首次运行请加 --setup"

#### Scenario: 非关键缺失仅警告

- **WHEN** 仅存在非关键缺失（如大日志不存在、同平台 backend 占用端口）
- **THEN** 自检以退出码 1 输出警告，不阻止测试运行（heavy 会因大日志缺失而 skip）

#### Scenario: 跨平台 backend 占用阻止运行

- **WHEN** 端口 12345 被占用
- **AND** `/api/platform` 返回的平台与本机 `platform.system()` 不一致
- **THEN** 自检标记为 crit 并以退出码 2 结束
- **AND** 输出明确提示：先停止 Windows 上的 LogLayer backend，再用 WSL backend 运行 e2e
- **AND** `npm run e2e` 不得继续启动测试

#### Scenario: 平台探测失败按端口占用警告处理

- **WHEN** 端口 12345 被占用，但 `/api/platform` 超时、返回非 JSON 或非字符串
- **THEN** 自检不得误判为跨平台，按普通端口占用警告处理（退出码 1）
- **AND** 不阻止测试运行
