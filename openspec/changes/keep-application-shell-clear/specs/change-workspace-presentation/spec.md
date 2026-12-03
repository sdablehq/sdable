## MODIFIED Requirements

### Requirement: Change 操作回读提示归入所属处理区域

绑定 Change 的操作在结果未知、命令已返回但操作记录尚未取得，或读取失败时，系统 SHALL 在该 Change 的既有处理区域保留可读提示与查看入口，SHALL NOT 在 App 顶端展示脱离该对象的常驻回读提示。非验收操作 SHALL 归入详情运行区域；验收操作 SHALL 复用需求与验收中的既有摘要与详情入口，不重复增加另一份入口。普通提示 SHALL 使用可读的操作说明，不直接以内部 Change ID 充当主体。

状态 SHALL 区分结果未知、记录待读取与读取失败。已确认业务结果 SHALL 不因观察失败而被改写。取得精确匹配的记录后，系统 SHALL 解除相应回读等待；实际执行进度与失败 SHALL 继续由原执行记录呈现。查看与关闭 SHALL 复用原操作身份和进度展示，SHALL NOT 重发业务命令、改变生命周期或补造 Human 确认。真实异常 SHALL 继续通过统一错误报告入口。无 Change 归属的 Preview 服务集成回读 SHALL 在所属项目的 Preview 设置中呈现，并继续复用原请求身份、进度弹窗和读取入口。

#### Scenario: 返工记录待读取时在对象内查看

- **WHEN** Human 执行返工，命令已返回但对应操作记录尚未读到，并关闭进度弹窗
- **THEN** 该 Change 的详情运行区域 SHALL 保留记录待读取提示与查看入口，App 顶端 SHALL 不显示该请求的常驻裸提示
- **AND** 主动查看 SHALL 打开同一请求的既有进度弹窗，不重新提交返工

#### Scenario: 匹配记录到达后解除等待

- **WHEN** 系统取得与原请求精确关联的操作记录，无论记录处于活动、成功、失败或取消
- **THEN** 系统 SHALL 解除该请求的记录待读取提示，并沿原执行展示读取真实状态与诊断
- **AND** SHALL NOT 用其他请求的记录或仅凭 Change 阶段结束等待

#### Scenario: 结果未知或读取失败仍可核对

- **WHEN** 原请求结果不能确认，或读取原请求记录失败
- **THEN** 所属处理区域 SHALL 分别表达结果未知或读取失败，保留原身份的核对入口
- **AND** 已确认的业务结果 SHALL 保持，读取失败不得伪装成正常等待、业务失败或完成；重读 SHALL 不重发业务命令

#### Scenario: 切换 Change 不串入旧提示

- **WHEN** Human 从 Change A 切换到 B，随后 A 的结果迟到，再返回 A
- **THEN** A 的结果 SHALL 在 A 的原请求范围结算，B 和 App 顶端 SHALL 不显示 A 的常驻回读提示
- **AND** 返回 A 时 SHALL 能通过所属处理区域查看仍未确认的请求；迟到结果 SHALL 不自动重新打开已关闭弹窗

#### Scenario: 验收沿用已有摘要入口

- **WHEN** 绑定 Change 的验收请求需要核对结果或重读记录
- **THEN** 系统 SHALL 复用该 Change 需求与验收的现有摘要和进度详情，不在运行页或 App 顶端重复展示回读入口
- **AND** 查看与关闭 SHALL 不提交 Accept、停止或恢复命令

#### Scenario: Preview 服务集成在所属设置中核对结果

- **WHEN** 无 Change 归属的 Preview 服务集成需要核对原请求结果，且原进度弹窗已关闭
- **THEN** 所属项目的 Preview 设置 SHALL 提供核对入口，应用外壳及其他页面 SHALL NOT 插入该请求的常驻提示
- **AND** 查看或重读 SHALL 复用原请求，SHALL NOT 重新执行集成
