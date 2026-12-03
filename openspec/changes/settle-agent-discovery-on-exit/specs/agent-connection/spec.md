## ADDED Requirements

### Requirement: 关闭中断的目录发现保持可恢复

Host SHALL 使用现有目录 generation 结算明确的资源关闭中断，使本轮 Loading 返回 Pending；不得发布 Ready、制造 Provider 故障或覆盖更新代次。目录刷新命令的完成只表示本轮结算，实际目录资格仍以 Host 目录投影为准。真实失败继续保留 Failed 及原诊断。

#### Scenario: 关闭中断结束原发现代次

- **WHEN** 当前 Loading 代次的发现返回明确且无处理失败的资源关闭中断
- **THEN** Host SHALL 结束该代次、清空其未成立目录与失败诊断，并投影 Pending
- **AND** 同次中断 SHALL NOT 进入全局后台故障报告，旧代次迟到结果 SHALL NOT 覆盖新代次

#### Scenario: 返回应用后恢复未完成目录读取

- **WHEN** Human 取消退出、从退出失败返回应用，或共享关闭路径的更新操作已返回，正常准入已恢复
- **THEN** Host SHALL 通过原发现入口只补充已配置 Agent 的 Pending 目录，复用在途去重
- **AND** Ready 与真实 Failed 目录 SHALL 保留，不自动重试真实失败、不重新测试配置、不重放 Prompt、Turn 或已停止业务

#### Scenario: 中断伴随处理失败

- **WHEN** 目录发现已观察到关闭中断，但随后结果保存、输出读取或清理发生真实失败
- **THEN** 本轮 SHALL 保留原主结果和 handling failure，继续报告实际未完成事项
- **AND** SHALL NOT 作为无故障 Pending 结算隐藏该失败
