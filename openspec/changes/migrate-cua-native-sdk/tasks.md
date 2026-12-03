# Tasks

- [x] 1. 检查 Current、active Change、官方 SDK 与现有责任边界，归集替换清单。
- [x] 2. 在施工前建立 delta，保留被修改 Requirement 的全部既有 Scenario。
- [x] 3. 删除手写 CUA MCP transport，接入官方原生 SDK 并适配所有生产调用方。
- [x] 4. 固定依赖并独立交付 SDK 原生库与运行闭包，验证签名和新增依赖的许可边界。
- [x] 5. 迁移受影响测试，覆盖完整结果、会话、失败、无重放和恢复。
- [x] 6. 运行 OpenSpec、Scenario coverage、类型和相关实现检查，记录通过项、既有失败及 native/Agent 证据范围。
- [x] 7. 审查本次 diff 并以独立 commit 收束工程改动。
- [ ] 8. 在签名 Host 中完成真实窗口和真实 Agent 验收后，再处理 Current 推广；本次保留 Proposed。
