# 本机操作追踪
## Why
开发者从失败详情只能读取近期 Host 日志，无法从一次正常操作定位等待、执行、回送或未确认结果。
## What Changes
按确证的请求、运行和发生身份串起阶段，独立保留受限的事前事件。提供设置中的查询、材料预览和离线读取。保留现有通知、连接信息披露限制和恢复权。
## Capabilities
### Modified Capabilities
- diagnostics/run-diagnostics
- user-interface/diagnostic-reading
## Impact
只涉及桌面宿主、前端与已有调用交接。无外传、业务数据迁移或账号要求。
