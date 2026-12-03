## ADDED Requirements

### Requirement: 首条消息持久接纳与 Git 执行准入分离

Human 的普通首条消息 SHALL 继续以 Session 与 Pending 消息的原子提交接纳。Host SHALL 不因当前 worktree 的 Git 状态或 Host Git 写入占用提前拒绝该持久接纳。需要实际运行 Agent 时 SHALL 使用 Turn 所属的真实执行目录、原生权限和现有写入协调边界。明确选定 Agent 或仅剩一个可用候选的普通首条消息 SHALL 在连接准备前持久接纳；多个可用候选确实依赖连接结果时 MAY 先完成选择。

#### Scenario: 首条消息在 Git 写入占用期间提交

- **WHEN** Project 仍可接纳会话而当前 Workspace 有未完成 Host Git 写入
- **THEN** Host SHALL 允许接纳并保留原队列身份；实际派发 SHALL 遵守原 Git 执行准入与队列恢复规则

#### Scenario: 明确选定的 Agent 尚未连接

- **WHEN** 普通首条消息明确指定 Agent 与模型，或经有效设置筛选后仅有一个可用候选，且该选型目录已 Ready、会话范围有效
- **THEN** Host SHALL 原子接纳 Session 和 Pending 消息，无需等待 Provider 启动或初始化
- **AND** 派发失败 SHALL 沿队列错误与恢复路径保留原输入和诊断

#### Scenario: 首条消息回执丢失

- **WHEN** Human 以相同请求身份重试已接纳的首条消息
- **THEN** Host SHALL 返回原 Session 和队列身份，即使该 Provider 或目标当前不可用
- **AND** 不同输入 SHALL 被拒绝，不能重复写入或派发

#### Scenario: 结算清理正文后按首次接纳身份重放

- **WHEN** 已接纳输入的可编辑内容发生变化，或者队列结算已清理原正文和附件，Human 使用原请求身份重试
- **THEN** 系统 SHALL 按首次接纳的不可变输入指纹判断重放；相同输入返回已有结果，空输入或变更输入 SHALL 被拒绝
- **AND** 重放 SHALL NOT 再次派发，已清理正文 SHALL NOT 作为可匹配输入

### Requirement: 展示补齐独立于 Turn 派发

已接纳 Turn 的展示投影 SHALL 独立于 Provider 派发。

#### Scenario: 已接纳 Turn 的展示补读仍在进行

- **WHEN** Turn 已接纳，且展示还需补读历史页、队列状态或 Board 摘要
- **THEN** Host SHALL 发布已接纳的身份，并允许 Turn 使用已提交的事实继续派发
- **AND** 展示补读 SHALL 继续按原 Session 与 Project 归属更新；失败 SHALL 不改变已接纳 Turn 的执行结果

#### Scenario: 新 Session 首段正文不等待历史补读

- **WHEN** Host 接纳新 Session 的首个 Turn，而展示补读仍未结束
- **THEN** Host SHALL 用该 Session 已接纳的初始展示事实建立实时接收，再派发 Prompt；WebView SHALL 能在历史补读前显示属于该会话的正文
- **AND** 迟到历史与实时增量 SHALL 按现有快照代次、消息身份及 revision 合并，保留更近的正文与原输入顺序；旧范围更新 SHALL 不进入当前会话

### Requirement: 绑定 Spec 会话仅检查选中的目标

Specs 总体 Session SHALL 使用无 Subject 的范围。Human 明确从某条 Spec 发起会话时，Host SHALL 只确认选中 key 对应的 Markdown 文件存在。内容、解析与版本 SHALL 由实际材料读取处理。

#### Scenario: 绑定 Spec 不读取无关正文

- **WHEN** Human 从已选中的 Spec 发起 Session，且另一条 Spec 正文无法读取
- **THEN** Host SHALL 根据选中 key 接纳可用目标，不因无关正文失败
- **AND** 缺失目标或不能映射到 Specs 目录内 Markdown 的 key SHALL 被拒绝

### Requirement: Draft 可提前准备可接管的 Agent 传输

普通 Draft 的可用 Agent 与原生权限已经确定时，Host MAY 在消息提交前准备可用于实际派发的传输。Host SHALL 仅在传输所有者内部关联预留键。未接管的预热传输由应用级 ACP owner 持有，不占用项目的业务 Session 或持久数据句柄。Draft SHALL 保持自己的本地身份，且 SHALL NOT 创建产品 Session 或发送业务 Prompt；首条消息的原子提交继续拥有产品 Session 身份。

#### Scenario: 首条消息接管兼容传输

- **WHEN** 首条普通消息已接纳，且准备传输的 Agent、设置和原生权限仍匹配
- **THEN** 实际派发 SHALL 可复用同一个传输，并使用已接纳 Session 的工作目录和工具边界打开 Provider Session

#### Scenario: Draft 离开或准备依据变化

- **WHEN** Draft 关闭、Project 关闭，或 Agent、设置、原生权限变化
- **THEN** 未接管的准备传输 SHALL 可释放，新的派发 SHALL 使用匹配的依据
- **AND** 提前准备失败 SHALL 不阻止首条消息持久接纳；真实派发沿既有错误和重试路径处理


#### Scenario: Project Stop 遇到未接管 Draft 清理

- **WHEN** Project Stop 遇到未被业务 Session 接管的预热传输
- **THEN** 尝试释放该传输 SHALL 独立于停止已接纳的 Session、Turn 和 Change。关闭项目也适用同一责任边界
- **AND** 清理失败 SHALL 保留真实诊断和原进程归属，供既有应用关闭流程处理剩余责任；SHALL NOT 将仍未确认关闭的传输报告为已释放

#### Scenario: Draft 清理失败不阻断发送

- **WHEN** 未接管的 Draft 传输在离开、变更或 Project Stop 后清理失败
- **THEN** Host SHALL 保留诊断并让 ACP owner 在退出时收口；正常消息接纳及其他无关传输不依赖本次清理结果
- **AND** 已接管的正式 Session SHALL 不被当作遗留 Draft 清理

#### Scenario: Human Change 讨论首次有效输入触发预热

- **WHEN** Human 打开绑定 Change 的普通讨论 Draft 并首次输入有效文本或添加附件
- **THEN** Host SHALL 可以准备可由提交接管的 Agent 传输
- **AND** 单独打开、聚焦或恢复 Draft SHALL 不启动该预热，Coordinator 派发任务 SHALL 不作推测性预热

#### Scenario: 当前 Agent 目录尚未 Ready

- **WHEN** 当前 Agent 目录尚未完成准备或选型未验证
- **THEN** Composer SHALL 保留草稿，禁止提交并继续显示既有目录状态
- **AND** 选型就绪后 SHALL 允许按原始输入提交，正式 Provider Session 可以随后建立

#### Scenario: 总体讨论从 Board 接管预留传输

- **WHEN** Project Board 已打开且默认讨论 Agent 的目录 Ready
- **THEN** 应用 SHALL 在后台准备一份可被下次总体讨论接管的传输
- **AND** 结束或离开上一份 Draft 后，应用 SHALL 可以准备下一份预留
