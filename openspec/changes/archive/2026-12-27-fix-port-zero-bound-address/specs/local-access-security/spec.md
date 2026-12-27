# Spec Delta

## ADDED Requirements

### Requirement: CLI 临时端口使用实际绑定端口输出访问地址

当以 `--port 0` 启动本地宿主时，绑定成功后 MUST 读取监听套接字的实际端口，并将其用于启动日志 URL、显式/自动令牌的访问 URL 以及浏览器打开地址；不得输出或打开端口 `0` 的地址。非 0 端口行为保持不变。

#### Scenario: 临时端口启动日志

- **WHEN** 以 `--no-browser --port 0` 启动 `loglayer`
- **THEN** stderr 的监听日志打印 `http://<host>:<actual_port>` 且 `<actual_port>` 大于 0
- **AND** 服务监听在同一个实际端口上
