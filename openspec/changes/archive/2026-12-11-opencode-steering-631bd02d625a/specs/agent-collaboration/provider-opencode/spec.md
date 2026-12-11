## ADDED Requirements

### Requirement: OpenCode 按目标 Turn 的消息切换认定同轮消费

OpenCode 适配器 SHALL 将 injected 解释为接纳。在缺少可关联的直接消费回执时，Sdable SHALL 接受以下推定：同一认领、同一原 Turn 的助手输出首次从当时的 messageId A 切换到 B 时，该输入被认定已由原 Turn 消费，位置为 A 之后、B 之前。推定归 OpenCode 适配器，Host 使用既有投递结果与位置接口。

#### Scenario: 接纳后原 Turn 的助手输出切换消息

- **WHEN** 可引导的原 Turn 接纳一条认领输入且助手输出从 A 切换到不同的 B
- **THEN** 适配器 SHALL 将该输入报告为已消费，并关联 A 与 B 之间的位置。Host SHALL 按原身份发布一次，冷回放依原生顺序呈现。重复分块、相同正文或迟到回包不得产生第二个锚点。

#### Scenario: 原 Turn 结束前只有接纳或同一段输出

- **WHEN** 接纳后尚无有效切换，或原 Turn 停止、结束、断连后其他 Turn 才产生新消息
- **THEN** 适配器 SHALL 保留已知事实并沿用未消费或未知的恢复规则；不能借用另一 Turn 的输出确认原输入，也不能由恢复查询触发重发。已结算输入仍沿原位置回放。