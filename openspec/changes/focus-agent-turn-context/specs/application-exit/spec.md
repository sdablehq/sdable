## ADDED Requirements

### Requirement: Turn 准入消费所属范围的关闭通知

应用、Project 和 Change 的关闭及 Definition 投影 SHALL 使用各自写入 owner 发布的派发门禁。Project 激活 SHALL 恢复需要延续的 Accept、Change 清理和 Definition 门禁。Turn 注册 SHALL 与门禁变更共享现有原子边界。

#### Scenario: 关闭和 Turn 注册同时发生

- **WHEN** 关闭 owner 开始收束，而该范围仍有新 Turn 请求
- **THEN** 关闭先取得准入边界时 SHALL 拒绝新 Turn，已经注册的 Turn SHALL 被纳入原关闭收束
- **AND** 已提交但尚未完成的 Accept 集成收尾、Change 清理或 Definition 投影 SHALL 在应用重启后保留相应门禁
