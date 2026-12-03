> 2026-10-15 部分推广记录：“Attempt 日志区分尚未产生与读取失败”完整 Requirement（3 个 Scenario）已随 Attempt 系统契约推广至 Current，原 active 差量中的对应条款已移除。其他 Requirement 继续 Proposed。下文原实施记录和未验证边界保留为历史，不因本次推广改写通过结果；详见推广记录。

## 1. 修复与验证

- [x] 归集共享材料根错误与首次日志空状态，检查 Current / active delta 与复用边界。
- [x] 在启动入口、Tilt 子进程和 worker 之间显式传递共享安装目录，保留项目资源根。
- [x] 修复日志未产生时的空读，保留真实失败与游标恢复语义。
- [x] 执行 OpenSpec 校验、Scenario coverage 和受影响测试。
- [x] 审查差量并以独立 commit 收束；记录原生 App 与真实 Agent 的验证范围。
