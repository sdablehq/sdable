## ADDED Requirements

### Requirement: 运行配置查看独立于编辑能力

系统 SHALL 在 Change 定义页持续展示运行配置区，复用既有服务目录、资格和 Change 服务选择投影。界面 SHALL 在 Core 的运行配置编辑能力允许时提供修改入口；可编辑 Draft 与健康 Running 的写入及下一次生效边界由 configure-services-for-next-run 规定；能力不可用 SHALL 只禁用服务选择，不隐藏配置区、不发送选择写入，也不改变运行冻结、生命周期或 Agent 权限。空选择 SHALL 保持为空，读取错误 SHALL 沿用既有错误展示，不据此开放编辑。

#### Scenario: Draft 编辑后进入 Running

- **WHEN** Human 在可编辑 Draft 中保存服务选择，随后同一 Change 的投影进入 Running
- **THEN** 定义页 SHALL 保留运行配置及已读取的选择，并依 Core 运行配置编辑能力允许编辑下次运行的选择
- **AND** 鼠标或键盘保存 SHALL 仅修改下一次运行选择，不改变本轮快照

#### Scenario: 无编辑能力时重新查看

- **WHEN** Human 打开或重新打开 Ready、Done、Cancelled，或运行配置编辑能力被阻止的 Draft/Running 的定义页
- **THEN** 运行配置 SHALL 保持可展开、可读取，全部服务选项不可编辑，包括已选择但当前未就绪的服务
- **AND** 显式空选择 SHALL 保持所有选项未选中，不为展示而保存或补选服务

#### Scenario: 配置读取失败后恢复查看

- **WHEN** 无编辑能力的 Change 读取配置失败，随后读取恢复并重新打开定义页
- **THEN** 界面 SHALL 先在保留的配置区展示实际读取错误，恢复后展示读取到的服务选择
- **AND** 失败与恢复期间 SHALL 均不开放编辑或发送选择写入
