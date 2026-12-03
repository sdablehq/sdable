## ADDED Requirements

### Requirement: 讨论正文区无可展示会话时保持空白

没有可展示的会话或 Draft 时，讨论正文区 SHALL 保持空白。会话详情可用后，界面 SHALL 按既有会话历史与正文规则展示该会话。

#### Scenario: 已选会话详情尚未返回

- **WHEN** Human 打开已有 Session，界面已经选中该 Session 且会话详情尚未返回
- **THEN** 讨论正文区 SHALL 保持空白
- **AND** 会话详情可用后，讨论正文区 SHALL 按既有规则展示所选会话的内容
