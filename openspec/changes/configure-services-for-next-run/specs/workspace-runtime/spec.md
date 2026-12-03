## ADDED Requirements

### Requirement: Change Service 选择作为下一次运行输入

系统 SHALL 在可编辑 Draft 与健康 Running 中允许 Human 保存 Change 的 Service 选择，并 SHALL 通过独立的 Core 运行配置编辑能力投影和验证权限，不借用 Definition 编辑权。Ready、Done、Cancelled 及清理或关系异常等既有拒绝状态 SHALL 不开放该写入。选择 SHALL 使用既有 revision 检查原子保存；已保存选择仅表达下一次显式运行输入，不启动或停止资源、不改写当前 AttemptRuntimeBasis 或 Definition。

#### Scenario: Running 保存下一次选择
- **WHEN** Human 在健康 Running 中选择或反选 Service，包括 Agent 当前正在执行时
- **THEN** 系统 SHALL 保存下一次运行的选择，并保持当前运行、当前 Agent 环境和本轮快照不变
- **AND** 正在运行的普通 Turn SHALL 不单独阻止该选择保存

#### Scenario: 不可编辑阶段和关系异常
- **WHEN** Ready、Done、Cancelled 或已有拒绝状态的 Change 请求修改 Service 选择
- **THEN** Core/Host SHALL 拒绝写入，界面 SHALL 仍允许读取配置

#### Scenario: 显式取消全部服务
- **WHEN** Human 反选最后一个 Service 并保存
- **THEN** 系统 SHALL 保存显式空集合，不恢复 Project 默认目标，不立即停止本轮资源
