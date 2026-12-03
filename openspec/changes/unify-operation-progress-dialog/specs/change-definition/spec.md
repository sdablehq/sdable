## MODIFIED Requirements

### Requirement: DefinitionRevision 通过唯一提案交互精确应用

DefinitionRevision SHALL 使用独立业务类型和 Agent payload；持久交互 SHALL 只引用唯一权威 proposal。Draft、Running 与 Ready SHALL 通过同一业务交互幂等提交、确认或拒绝标题、Description 和 OpenSpec 的任意有效非空组合，无需另报文字 blocker。Host SHALL 在提交时以已绑定的隔离材料校验 OpenSpec，确认时核对提案版本、fingerprint 和 supersession，并在 Change 的同一一致性边界保存已确认的 Host 材料、派生结果及 Human 决定回执。采纳 SHALL 使用该提案已登记的明确修改、校验结果和派生内容，来源聊天可用时沿可信锚点展示已保存的决定，无需重读 Current Spec、重建隔离检出或读取整 Project 的会话。Host 材料写入 SHALL 独立于 WorkRound、Session 的活动 Turn、执行工作区及其写入资格。待确认提案 SHALL 不替代已确认内容。已提交的 Human 响应 SHALL 能按原身份重读。

工作区消费已确认文档时 SHALL 使用该修订保存的文档和元数据，在自己的写入边界校验工作区归属及目标文件基础。未完成、冲突或中断的工作区更新 SHALL 保留可恢复的工作区状态与原材料确认，不影响后续材料修订。执行侧 SHALL 保留逐目标并发保护和原子发布，已匹配目标 SHALL 跳过，仅删除该修订明确移除且基础可证的文件。第三方修改和历史未知材料 SHALL 保留，旧 Ready 与当前资格继续按已确认 Definition 和精确 Candidate 判定。

#### Scenario: 提案提交与确认分开

- **WHEN** Agent 在 Draft、Running 或 Ready 提交合法精确 proposal
- **THEN** 系统 SHALL 保存一份 proposal 和登记回执，聊天交互按该回执展示；Human 确认前当前标题、Definition 和 Ready SHALL 不变，也不额外创建文字 blocker

#### Scenario: 采纳 Ready 的提案

- **WHEN** Human 采纳精确、未过期的 Ready proposal，且 Description 或 OpenSpec 存在实际变化
- **THEN** Core SHALL 在同一一致性边界使旧 Ready 失效并应用新 Definition 为 Running，同时应用提案中明确提供的标题；旧 proof/history SHALL 保留且不自动适用新 basis；仅处理 SHALL 不启动 Agent

#### Scenario: 拒绝或 ignore 提案

- **WHEN** Human 拒绝或 ignore 当前提案
- **THEN** 本次提案 SHALL 结束且旧 Definition 与 Ready 保持；ignore SHALL 仍为未答，不伪造拒绝答案

#### Scenario: 过期或已替代提案

- **WHEN** 已确认材料版本或 fingerprint 变化，或 proposal superseded
- **THEN** handler SHALL 拒绝误应用并保留事实和输入，不覆盖当前 Definition

#### Scenario: WorkRound 运行中采纳独立 Session 的方案

- **WHEN** Change 的 WorkRound 正在执行，独立 Session 提交已校验的方案，Human 采纳该精确提案
- **THEN** Host SHALL 提交材料修订与 Human 响应；活动 Turn SHALL 继续按其自身生命周期处理
- **AND** Host SHALL 允许准备、提交和采纳后续基于当前材料的修订，即使执行工作区仍未消费上次修订

#### Scenario: 确认后文件投影失败恢复

- **WHEN** 执行侧消费已确认方案时遇到并发修改、工作区冲突或写入中断
- **THEN** 执行侧 SHALL 保留冲突文件并报告实际目标，恢复时 SHALL 复用已保存的材料和已写入的目标
- **AND** 已确认方案与 Human 响应 SHALL 保持有效，后续材料确认 SHALL 继续独立进行
- **AND** 材料未同步时 SHALL 不得派发下一 worker。失败 SHALL 保留实际诊断，恢复 SHALL 继续原确认留下的投影

#### Scenario: 首次无文档基础与投影围栏

- **WHEN** contract-only Definition 首次消费已确认文档，或投影期间另一启动到达
- **THEN** Host SHALL 精确验证真实无文档目标基础，并复用 Change 范围围栏和短锁；目标基础改变 SHALL 阻止文件覆盖，其他 Change SHALL 不被全局锁阻塞

#### Scenario: 实际方案写入目标冲突拒绝覆盖

- **WHEN** Host 消费已确认文档时，实际目标被并发修改、存在未解决的目标 Git 冲突，或工作区归属不能证明
- **THEN** Host SHALL 指明实际目标和原因，保留原文件及已提交的确认
- **AND** 其他文件的代码冲突、全局 dirty 状态或分支推进 SHALL 不替代该目标检查

#### Scenario: 标题确认响应丢失后恢复原结果

- **WHEN** 仅标题变化的修订已完成 Core 提交，但响应或界面刷新失败
- **THEN** 重试 SHALL 读取或重放同一确认命令的原结果，不重复应用、不重新索取确认、不创建文件投影任务
- **AND** 刷新或重启后 SHALL 显示已保存标题、原交付状态与原决定回执

#### Scenario: Draft 采纳不依赖冻结定义或执行现场
- **WHEN** Human 确认精确、未过期的 Draft proposal
- **THEN** Host SHALL 复用隔离校验结果和 Core 的同一修订确认边界，原子保存明确修改、适用派生内容及决定回执
- **AND** Change SHALL 保持 Draft，源检出 SHALL 不因保存而被改写；系统 SHALL 不创建 Attempt、执行工作区或冻结 Definition
- **AND** 未改变文档时 SHALL 不创建文档投影；需要文档时 SHALL 使用所属隔离材料和持久文档结果，不调用依赖 Running 执行工作区的投影准入

#### Scenario: Draft 保存失败与结果未知
- **WHEN** Draft 修订在 Core 提交前失败，或提交已经完成但响应、界面刷新或后续收尾失败
- **THEN** 提交前失败 SHALL 保留原 Draft 和可读提案；提交后 SHALL 以原命令回执为准，保留已采纳的整份结果并仅恢复真实未完成工作
- **AND** 重试或重启 SHALL 先核对原身份，不重复应用、不重新索取已成立的确认，也不把成功回执当成 Approve & Run

#### Scenario: 拒绝 Draft 修订保留原内容
- **WHEN** Human 拒绝或忽略 Draft 的精确提案
- **THEN** 系统 SHALL 保留原标题、Description、文档、Requirements 和 Draft 状态，并记录真实处理结果
- **AND** 忽略 SHALL 保持未答语义；普通聊天、关闭审阅面和继续讨论 SHALL 不采纳提案

#### Scenario: 执行侧消费已确认的工作区文档

- **WHEN** 执行侧需要使用尚未消费的已确认文档
- **THEN** Host SHALL 在 Change 范围内协调工作区写入，复用已校验的文档与元数据，并回读验证实际目标
- **AND** 无关项目、分支及文件 SHALL 保持；目标材料完成同步前 SHALL 不得将旧工作区文档归为当前已确认方案的交付证据

#### Scenario: 常规推进与停止后恢复使用相同的材料准入

- **WHEN** WorkRound 常规推进或停止后 Resume 准备启动 worker
- **THEN** Host SHALL 通过同一个材料准入边界消费尚未写入托管工作区的已确认文档；存在待消费文档时 SHALL 按确认顺序完成目标回读并记录投影回执之后才可派发 worker
- **AND** 若文件投影受阻，或派发准入时冻结 Definition 已改变，Host SHALL 阻止该次派发，并保留原确认及可恢复状态
- **AND** 没有待消费文档时 SHALL 直接沿原启动流程推进，不因材料准入扫描工作区、重验已同步文件或加载完整 Change；文件发布与回执由原投影 owner 保证，Turn 提交 SHALL 只核对当前冻结版本及未结清的旧式批准，不重复读取投影历史队列

#### Scenario: Coverage 与本轮冻结材料版本一致

- **WHEN** 本轮验证使用工作区 OpenSpec 文件与 Scenario 映射清单
- **THEN** 校验 SHALL 使用本轮由 Sdable 提供的冻结材料版本核对清单与文件内容，并在结果中记录版本
- **AND** 旧版文件与旧版清单即使内部一致，校验 SHALL 拒绝把结果归入当前冻结版本
- **AND** 校验 SHALL 以本轮版本、已取得的原文、实际文件和 Scenario 映射的一致性为限，不重复审计原文传输分页或以多组摘要重复证明已经逐字比较的内容

#### Scenario: 来源展示缺失仍可处理同一提案

- **WHEN** 来源会话归档、删除、聊天 interaction 缺失或聊天通知失败
- **THEN** Host SHALL 按 Change、提案版本、指纹和命令身份独立接纳或回读精确 Human 决定。聊天和 Change 页面 SHALL 调用同一领域命令。等待状态、进度与所属轮次的交接 SHALL 读取业务结果。展示失败 SHALL 不回滚决定或使成功响应变成业务失败。

### Requirement: 未采纳修订不改变当前交付资格

Ready 与 Accept SHALL 使用当前已确认的 Definition 和精确 Candidate。待处理编辑和待确认提案 SHALL 不阻止当前方案的交付。Human 采纳实际改变 Description 或 OpenSpec 的修订时，Core SHALL 同事务使旧 Ready 失效；仅改变标题 SHALL 保留 Ready 及原交付依据。

#### Scenario: 复核期间出现新的编辑

- **WHEN** Ready 复核期间 Human 保存新的编辑
- **THEN** 编辑保持待处理，最终转换 SHALL 校验已确认 Definition、精确材料与独立代码门禁

#### Scenario: Contract-only 首次补充文档

- **WHEN** 已确认 Definition 尚无文档，Agent 提交首次文档修订
- **THEN** Host SHALL 以已确认的无文档基础校验，执行目录是否存在 SHALL 不影响材料确认
- **AND** 执行侧消费时遇到工作区已有文件 SHALL 按目标归属与冲突规则处理

#### Scenario: 修订投影不持有全局执行锁

- **WHEN** 执行侧需要将已确认的文档写入固定工作区
- **THEN** Host SHALL 沿用 Change 范围内的写入排他，并在文件 IO 之前释放全局执行锁
- **AND** 工作区写入 SHALL 不影响 Host 材料修订的准入
