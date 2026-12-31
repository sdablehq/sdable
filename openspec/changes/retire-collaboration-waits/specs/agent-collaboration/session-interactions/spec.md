## ADDED Requirements

### Requirement: URL 完成后释放原生交互

Host SHALL 在已协商的 URL 操作完成时按原请求结算一次，并允许清理未关闭的交互后继续处理同一连接。

#### Scenario: 对端完成时弹窗仍在等待

- **WHEN** 原请求仍有效且匹配的完成通知到达，弹窗清理又撤回同一请求
- **THEN** Host SHALL 只向原请求写出一次完成结果，拒绝迟到响应并继续处理后续消息
