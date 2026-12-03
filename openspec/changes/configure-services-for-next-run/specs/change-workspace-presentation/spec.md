## ADDED Requirements

### Requirement: 运行配置简洁展示下次选择

Change 定义页 SHALL 持续展示运行配置并由 Core 的 editRuntimeSelection 能力控制写入。Running SHALL 允许修改下一次 Service 选择。配置区 SHALL 直接呈现服务选项，不展示下次生效说明、本轮选择摘要及服务依赖自动启动说明。勾选 SHALL 只表达保存的下一次选择，不用于推断本轮运行事实，也不持久化第二套待生效状态。其他只读阶段仍可查看。

#### Scenario: 简洁展示下次配置
- **WHEN** Human 在 Running 查看配置或修改下一次选择
- **THEN** 配置区 SHALL 直接展示下一次服务选择，不附加下次生效、本轮选择或依赖自动启动的说明
- **AND** 选择变化 SHALL 不改变本轮快照，显式空选择保持为空

#### Scenario: 读取失败和保存冲突
- **WHEN** 配置读取失败，或者选择保存发生 revision 冲突
- **THEN** 界面 SHALL 保留真实错误，不把失败伪装为空配置或保存成功，并允许在既有权限内恢复读取与重试
- **AND** 跨 Change 的迟到结果 SHALL 不覆盖新对象的配置
