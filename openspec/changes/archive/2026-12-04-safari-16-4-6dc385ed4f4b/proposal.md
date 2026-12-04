## Why

Sdable 前端以 Safari 16.4 为构建目标，所用的 Base UI 1.7.0 也覆盖该版本。全局通知却在挂载时直接查询 `:popover-open` 并调用 Safari 17.0 才提供的 Popover API，使通知的实际运行门槛高于前端基线。故障现场中，这个选择器抛出异常，Projects 根树随之卸载。基础错误反馈应在承诺的最低版本上可用。

## What Changes

全局通知统一使用 Base UI Toast 普通 Portal，在页面或当前活动模态框内展示同一份诊断。沿用原有通知资格、队列和关闭语义。`global-operation-error-messages` 与 `compact-error-feedback` 的在途差量约束展示位置及操作方式。

## Capabilities

### Modified Capabilities

- `user-interface/diagnostic-reading`：明确从 Safari 16.4 对应的 WKWebView 起，用户可在页面和活动模态框内操作当前错误通知。

## Impact

涉及全局通知的挂载点、可见性样式和异常隔离。以 16.4 对应的 WKWebView 和当前版本验证同一条展示路径，并在故障机或已核实的同版本环境复测。