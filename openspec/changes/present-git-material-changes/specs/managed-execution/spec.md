## ADDED Requirements

### Requirement: 运行中的 WorkRound 在 Ready 等待人工决定返工

WorkRound SHALL 在 Change 已达 Ready 后保留已结算结果。目标前进时验收检查提供基础变化结果供 Human 决定，原 Play 仅授权适用的 Running 工作。

#### Scenario: Ready 后目标材料超出 Candidate

- **WHEN** 资格读取或推进通知发现 Ready 的目标已变化，包括 WorkRound 为 Play 的情况
- **THEN** 保留 Ready、原 Candidate、正式 Review、草稿和轮次；提供检查提示，只有明确的人工 Rework 才可将该 Change 送回 Running。重复观察不派发 Worker。

#### Scenario: 现有控制或写入 owner 优先

- **WHEN** 已有未结算验收，或读者重复查看此前的基础变化
- **THEN** 保留原命令和资格，按原回执恢复；读取不能替代 Human 的返工决定。
