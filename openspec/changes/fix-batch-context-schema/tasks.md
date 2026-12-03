## 1. 诊断与契约

- [x] 1.1 定位真实失败、Agent 可见类型与对象数组重试结果。
- [x] 1.2 检查 Current、active delta、同根因分支及既有传输路径。

## 2. 实现与验证

- [x] 2.1 扩展生产 MCP stdio 回归并确认旧声明失败。
- [x] 2.2 复用同一属性定义补全操作分支。
- [x] 2.3 验证成功、拒绝与恢复路径。
- [x] 2.4 获得用户明确出站授权后运行真实 Codex ACP；批量读取通过，生成声明和首次材料调用均为对象数组，见 verification.md 与 evidence/live-codex-context.json。
- [x] 2.5 完成 OpenSpec、Scenario coverage、格式与范围检查，记录证据限制。

## 3. 工程收束

- [x] 3.1 审查 staged diff 并以独立 commit 收束本次工程改动；补充真实 Agent 验证记录并单独提交。
