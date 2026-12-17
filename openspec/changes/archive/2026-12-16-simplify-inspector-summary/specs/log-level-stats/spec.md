# Spec Delta

## REMOVED Requirements

### Requirement: 前端统计请求竞态约束

**Reason**: 前端不再在打开/切换文件时自动拉取级别统计，`useLogLevelStats` 已移除。

**Migration**: 未来若重新引入按需统计请求，需恢复同等竞态约束（只接受当前激活文件最新响应）。
