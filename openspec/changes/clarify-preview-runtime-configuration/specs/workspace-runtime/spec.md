## MODIFIED Requirements

### Requirement: Attempt 执行不要求 Service Binding

系统 SHALL 允许 Change 在未选择 Service 时创建并运行 Attempt，并在实际建立边界创建、保存和回读既有 AttemptRuntimeBasis，即使选中与有效服务集合为空。Service 仅为可选执行实例；仅被选择的服务受其资格和就绪门禁。保存空 Basis SHALL 不创建虚构 Binding/Preview，亦不额外要求安装 Node 或 Bundle。

已冻结空选择 SHALL 在普通重启、重读、恢复以及后续 Project 默认、Change选择或Node配置变化时保持原样；Human 明确再次运行时 SHALL 按 configure-services-for-next-run 的新运行准入输入重新采纳。空图不作为“所有服务已停止”的证明，不借此重新冻结为Project服务；非空图确认停止后采用当前配置的既有规则保持。Basis保存失败不得发布成功或新运行事实，恢复复用原owner和原子保存。

#### Scenario: Change 没有选择 Service

- **WHEN** Human 批准一个没有 Service 选择的 Change 运行
- **THEN** 系统 SHALL 创建 Attempt Runtime Basis 并允许 Attempt 运行
- **AND** SHALL NOT 创建虚构的 Service Binding 或 Preview

#### Scenario: Change 选择了 Service

- **WHEN** Human 批准一个选择了一个或多个 Service 的 Change 运行
- **THEN** 系统 SHALL 仅为所选 Service 及其依赖创建 Attempt Service Binding
- **AND** 这些 Service 的资格或就绪失败 SHALL 仅阻止依赖它们的执行能力

#### Scenario: 空选择重读和继续执行保持稳定

- **WHEN** 空Basis已保存，随后普通重启、重读、恢复或更改Project默认、Change选择、Node配置，且未发起明确再次运行
- **THEN** 系统 SHALL 回读原空选择，不绑定新增Project服务，也不因不存在的Service Node依赖拒绝继续
- **AND** 真正依赖Node的工具及非空Service资格仍遵循原准入

#### Scenario: 空 Basis 保存失败后重试

- **WHEN** 无服务Attempt建立Basis时发生持久化失败
- **THEN** Host SHALL 返回所属失败，不发布虚假成功或部分运行事实
- **AND** 恢复后在同一责任边界重试并回读，保持身份且不生成重复Binding

#### Scenario: 空服务基础不伪造 Node 身份

- **WHEN** 本Attempt有效服务图为空且没有可用的Node执行基础
- **THEN** RuntimeBasis SHALL 明确表达Node基础对此图不适用，不伪造版本、可用资格或有效digest
- **AND** 该表达只限空图，不放宽任何非空Service的Node、Bundle或资格检查
