# Proposal

## Why

- 非法日志确认对话框（`InvalidLogFileDialog`）的“重新检查”“提交转换”“取消转换”异步回调没有上下文新鲜度栅栏：用户在请求在途时关闭或卸载对话框，迟到的检查结果仍会调用 `onOpenFile`/`onClose` 打开文件，迟到的转换提交结果仍会启动轮询并遗留无人管理的后端转换任务。
- 取消请求在途时关闭对话框，会因 `activeOperationRef` 尚未清空而重复发送取消请求；取消失败后关闭也无法再触发取消补救，存在竞态与冗余请求。

## What Changes

- `frontend/src/components/InvalidLogFileDialog.tsx` 新增对话框会话代次 `sessionRef`：在打开上下文切换、关闭、卸载时递增，使所有在途异步结果（重新检查、转换提交、取消转换、轮询）作废。
- 重新检查结果过期时不再更新界面、打开文件或重复关闭；转换提交结果过期且后端已受理时立即尽力取消该转换；取消请求先清空活动操作引用避免重复取消，失败且对话框仍有效时恢复引用以允许关闭时重试取消。
- 新增先红后绿组件回归：关闭后在途重新检查结果不打开文件、关闭后在途转换提交取消后端操作且不轮询、取消请求在途关闭不重复取消。

## Capabilities

### Modified Capabilities

- `invalid-log-file-conversion`：新增「确认对话框异步结果与关闭/卸载栅栏」Requirement。

## Impact

- 仅 `frontend/src/components/InvalidLogFileDialog.tsx` 及其测试；协议/后端/README/HelpPanel/版本号/依赖无变化。
