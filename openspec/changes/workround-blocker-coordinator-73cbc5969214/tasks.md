## 1. WorkRound 语义和决议

- [x] 为事项标题、阻塞原因和需要的人工动作定义 Agent 工具说明。
- [x] 沿当前 Attempt 和 WorkRound 接受报告，复用 Coordinator 保存逐项答复、忽略及精确推进。
- [x] 用隔离 SQLite trace 验证决定和重放的事务不读取 Session、Turn 或普通交互。

## 2. 展示与旧实现退役

- [x] 从同一待决记录投影 Change 看板和 Discussion Rail，支持直接定位原事项。
- [x] 在 Change 详情卡的运行页展示未决事项并保留注意状态，聊天只在可定位的报告片段展示 pill。
- [x] 删除旧 Session HumanBlocker、原历史展示和恢复分支，登记开发期 Project 相邻版本清理。

## 3. 验证

- [x] 完成 OpenSpec、Scenario coverage、Core、Host 和定向浏览器验收。
- [x] 使用真实 Codex worker 提交两项，并在隔离原生 App 验证导航、答复、忽略和 Runtime 更新。
- [ ] 独立核对异步推进、漏通知与重启恢复。
- [ ] 由 unify-human-decision-projection 接管：待确认有效修订进入统一 Human 决策等待，采纳沿原 owner 保存和应用，Coordinator 重读后决定推进。
