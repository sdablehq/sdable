## MODIFIED Requirements

### Requirement: Change 启动采用显式依赖执行计划

Approve & Run 与再次运行 SHALL 使用同一依赖执行模型，在实际执行前将步骤及依赖关系持久化到既有 ActionExecution。计划 SHALL 根据已选 Service 与已有依赖定义派生，覆盖预检和材料准备、受管治理工具准备、Workspace 准备、遗留运行核查与清理、Tilt 启动、各 Service 就绪及 Agent 启动。没有 Service 时 SHALL 不启动 Tilt。启动创建失败补偿 SHALL 仅作用于所属 Start lifecycle 可证明的本次实际发布代次；后台 ImplementChange 目标或 Provider 失败 SHALL 保留错误并收束既有业务及 transport，SHALL NOT 自动关闭 Attempt Preview。Human 显式 Change / Project / App 组合停止 SHALL 继续分别调用 Session / Turn 与 Preview 各自 owner，不以后台目标失败替代显式组合停止授权。

Draft 首次启动的预检 SHALL 对人工 Approve & Run 和托管委托启动使用同一个 OpenSpec 检查，基于原启动请求绑定的已保存 Draft Revision 和精确目标 commit。检查 SHALL 复用现有应用 OpenSpec 校验器与隔离材料。执行检查并取得结论的结果 SHALL 与同一启动计划和回执关联，供人工和托管读取；不得用其他 Revision 或 commit 的结果替代，也不得把 Running 后再次运行当作 Draft 首次启动。

有适用 Definition 且校验通过时，检查 SHALL 记录通过；没有适用的可选 Definition 时 SHALL 记录不适用，并保留原无方案启动语义。校验器正常返回不通过时，检查 SHALL 记录为「需要修订」，保留原 issues（包含适用的 Spec 路径、Requirement 和 Scenario 诊断）。此结论 SHALL 阻止本次启动但不生成通用启动故障；系统 SHALL 保持 Draft、原 Definition 和原确认，SHALL NOT 冻结 Definition、绑定 Attempt 或派发 Agent。检查记录 SHALL 可回读，并允许 Human 前往该 Change 的既有 Definition 修订入口。

已进入检查但材料准备或校验运行未能取得可信结论时，系统 SHALL 记录为「检查失败」，保留原结构化故障与适用的清理诊断，SHALL NOT 显示为需要修订或假定通过。Human 确认修订后，或显式重试无法取得结论的检查时，新的启动 SHALL 依原准入重新固定 Revision 和 commit；原回执保持历史事实，SHALL NOT 重放同一命令或自动修改、确认 Definition。

#### Scenario: 首次启动或再次运行

- **WHEN** Human 请求 Approve & Run 或再次运行
- **THEN** Host SHALL 在对应步骤实际开始与完成时记录状态和时间，并只在前置依赖满足后启动消费者
- **AND** 复用已验证结果 SHALL 明确记录复用，不得伪装为重新执行
- **AND** Service 启动完成 SHALL 以其 readiness 成立为准，不得以进程创建成功替代
- **AND** Agent 启动完成 SHALL 以既有 ImplementChange 目标持久接纳并调度为准，不得等待整个目标到达 Ready；后续后台目标或 Provider 失败 SHALL 由目标保留原错误并收束既有业务及 transport，SHALL NOT 因此自动停止 Preview 或关闭整个 Attempt 运行资源
- **AND** Service / Preview 的独立生命周期及显式组合停止 SHALL 由各自 owner 处理；后台目标失败 SHALL NOT 取得新的 Preview stop / cleanup 权限

#### Scenario: 依赖失败

- **WHEN** 任一启动依赖失败
- **THEN** 执行记录 SHALL 保留具体失败与未执行的下游步骤，并执行原有受管补偿
- **AND** Start 创建失败 SHALL 在 Start 所属边界仅补偿本次实际发布代次；Start 准入失败或复用既有运行 SHALL NOT 授予外层关闭先前运行的权限
- **AND** Start 成功后的启动步骤失败 SHALL 仅按 Start 回传的本次发布代次补偿，重新准入时先核验当前 source 与预期代次一致，SHALL NOT 影响新代次或其控制；目标已持久接纳并调度后的后台目标 / Provider 失败 SHALL NOT 自动关闭 Preview
- **AND** 界面 SHALL 显示相同执行事实而非自行计时推断状态

#### Scenario: 导航与宿主重启

- **WHEN** Human 离开启动界面、返回 Change 或重新启动 Host
- **THEN** 最新启动计划与终态或中断状态 SHALL 可从持久执行记录恢复
- **AND** 重启 SHALL NOT 自动重新执行业务步骤或把中断步骤视为完成

#### Scenario: 目标基线前进后需要修订 Definition

- **WHEN** 人工或托管启动 Draft 时，已保存的 MODIFIED Requirement 缺少本次目标 commit 的 Current Scenario
- **THEN** OpenSpec 检查 SHALL 显示「需要修订」与原校验 issues，并绑定本次 Revision 和 commit
- **AND** Change SHALL 保持 Draft 且无新 FrozenDefinition、Attempt 或 Agent Turn，结果可由原启动回执读取
- **AND** 界面 SHALL 提供既有 Definition 修订入口，SHALL NOT 将正常校验拒绝显示为通用启动故障

#### Scenario: 修订后重新检查首次启动

- **WHEN** Human 通过既有流程确认补齐缺失 Scenario 的 Definition 后，再发起适用的首次启动
- **THEN** 系统 SHALL 在新请求的精确 Revision 和 commit 上记录本次检查通过，并沿原启动路径继续
- **AND** 原「需要修订」回执 SHALL 保持原样，不复用旧检查结论或旧确认
- **AND** 首次启动 SHALL 从本次已确认 Draft revision 的适用 Definition 与批准的精确 Git commit 准备材料，按该 revision 原子提交冻结依据、Attempt 和 Running。已确认修订可直接进入该路径；包括恢复在内的执行操作 SHALL NOT 以历史 DefineChange Action 的治理摘要作为准入条件。

#### Scenario: 可选 Definition 不适用

- **WHEN** 首次启动没有适用的可选 Definition
- **THEN** OpenSpec 检查 SHALL 记录不适用并保留既有启动资格，SHALL NOT 伪造检查通过、生成 Definition 或追加确认

#### Scenario: OpenSpec 检查无法取得结论

- **WHEN** 检查使用的精确材料无法准备，或校验器无法运行、读取或解析结果
- **THEN** 系统 SHALL 显示「检查失败」、保留原故障和适用的清理诊断，并允许按原启动规则显式重试
- **AND** SHALL NOT 将故障分类为「需要修订」、成立 Running 或派发 Agent
