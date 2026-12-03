## ADDED Requirements

### Requirement: 辅助初始化在资源关闭时保留中断语义

正常退出或更新关闭资源时，Host SHALL 由原资源 owner 明确区分关闭中断与真实失败，并等待现有资源与任务 owner 收束。该结果 SHALL 只说明已接纳工作未完成，SHALL NOT 声称工作未接纳、目录成功、资源已回收或必要记录已保存。界面 SHALL NOT 根据正在退出而屏蔽所有错误。

#### Scenario: 退出中断有限模型探测

- **WHEN** 已接纳模型发现的子进程被原 owner 的关闭信号终止，或其后续进程创建被该 owner 的关闭门禁拒绝
- **THEN** 原 owner SHALL 返回可识别的关闭中断，由目录发现正常结算而不报告 Provider 刷新故障
- **AND** 信号发送与结果接收 SHALL NOT 代替进程、输出和必要状态的收束确认

#### Scenario: 退出中断临时 ACP 发现

- **WHEN** 已接纳临时目录发现遇到原 ACP owner 的关闭准入拒绝，或该 owner 正常关闭输入后未收到完整响应
- **THEN** Host SHALL 保留明确的关闭中断，关闭与回收仍由同一个连接 owner 执行
- **AND** SHALL NOT 将此中断报告为模型配置或连接初始化故障

#### Scenario: 关闭与真实故障并发

- **WHEN** 退出期间 Provider 返回真实失败、探测超时，或出现 reader、资源清理、必要保存及结果接收失败
- **THEN** Host SHALL 保留原结构化错误与处理失败，SHALL NOT 仅根据关闭状态或错误文本改写为中断
- **AND** 未完成清理及保存 SHALL 继续阻止正常退出并保持已有显式重试路径
