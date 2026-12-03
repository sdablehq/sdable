## ADDED Requirements

### Requirement: 内部状态以所属事件推进等待方

由 Host 控制的队列、启动准备、更新状态和 Agent Settings 锁状态 SHALL 使用其 owner 的状态提交或释放通知推进消费者。初次订阅、重新可见和已知事件缺口可读取当前投影。真实重试期限独立于状态观察。

#### Scenario: 内部状态改变而窗口保持打开

- **WHEN** 相关 owner 提交状态更新或释放一轮工作
- **THEN** 订阅者 SHALL 从通知投影结果或触发一次范围内读取，无需等待固定周期
- **AND** 重新进入、事件缺口和实际派发失败 SHALL 继续使用所属快照与既有恢复语义
