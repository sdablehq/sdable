## ADDED Requirements

### Requirement: 实时 ACP 用量归原执行观察

系统 SHALL 按实时会话和 Turn 关联上下文占用、容量和可选的会话累计费用。

#### Scenario: 控制更新与历史回放

- **WHEN** 正文、工具和用量更新交错，之后读取历史
- **THEN** 系统 SHALL 只在实时路径报告可核对的用量快照，缺失保持未知，不叠加累计费用，不写入正文，不因回放再次记录。
