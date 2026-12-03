## ADDED Requirements

### Requirement: WorkRound 消费统一 Human 决策投影

Core SHALL 从 WorkRound blocker 与 Definition 原 owner 的已提交事实派生只读 Human 决策投影，保留事项类型、来源身份与适用范围。当前轮次的未决 blocker 与 Change 当前有效待确认修订 SHALL 阻止新的自动推进。Coordinator、工作摘要与运行页 SHALL 消费同一适用性规则；SHALL NOT 创建第二份决定、持久等待状态或为修订复制 blocker。待决 SHALL NOT 改写用户 play/pause。

#### Scenario: 修订提交后等待精确 Human 决定
- **WHEN** Running Change 有有效待确认修订，包含独立 Session 提出的修订
- **THEN** Coordinator SHALL 保留当前轮次并停止新自动派发，worker Turn 结束 SHALL NOT 被判为 incomplete、触发新轮次或累计无进展
- **AND** 已受理工作 SHALL 按原 owner 结算，普通聊天提议 SHALL NOT 建立等待

#### Scenario: 决定后重新判断推进条件
- **WHEN** 修订被采纳、拒绝、忽略或撤回，或 blocker 获得决定
- **THEN** Coordinator SHALL 从原 owner 重新读取，其他待决事项、手动暂停与材料应用失败 SHALL 继续阻止不被允许的推进
- **AND** 采纳 SHALL 等待已确认材料按原边界应用；重启 SHALL 保留原控制与恢复语义，历史或被替代提案 SHALL NOT 成为当前等待

#### Scenario: 自动准入与提案提交并发
- **WHEN** 自动工作准备期间新的有效提案已提交
- **THEN** 最终准入 SHALL 根据已提交 Human 决策事实阻止该自动工作，不产生重复轮次或错误的无进展结算
