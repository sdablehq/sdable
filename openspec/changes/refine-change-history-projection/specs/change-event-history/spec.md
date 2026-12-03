## MODIFIED Requirements

### Requirement: 历程由有界只读接口统一提供

系统 SHALL 提供按 Change 归属的有界历史读取族，返回历史版本、覆盖起点和当前适用性依据；续页及详情请求 SHALL 绑定预期历史版本。主线 SHALL 直接查询 Core 在原事件写入事务内维护的节点摘要，以主线节点为分页单位；原始事件、节点成员、步骤及执行关联 SHALL 各自按其稳定身份有界分页，不共享含义不同的游标。摘要 SHALL 不携带无界事件 ID、步骤或完整历史正文数组，普通主线读取 SHALL 不扫描原始 JSON 凑节点或为每个节点预取正文。

Core 历史 owner SHALL 唯一决定行动类型、展示级别、预设时间类型、来源、关联身份、结束时间、适用的耗时及结果，Host SHALL 透传该语义。前端 SHALL NOT 拼接对象时间、Action 当前值和命令结果来构造另一份历史，也 SHALL NOT 在已加载页面上另行决定事件是否进入主线。

#### Scenario: 分页与跨页关联

- **WHEN** 事件超过单页且相关 Action 或因果节点位于其他页，或分页期间发生 Delete
- **THEN** 系统 SHALL 保持稳定顺序并有界读取关联摘要，SHALL NOT 为展示拉取全库或猜测父节点；历史版本失效 SHALL 明确拒绝续页及详情，界面 SHALL 清除旧页后重读

#### Scenario: 纯读取与迟到响应

- **WHEN** 导航、通知、语言切换或旧请求返回触发历史读取
- **THEN** 系统 SHALL 仅读取事实，并拒绝其他Change或过期历史版本覆盖；SHALL NOT 探测环境或执行恢复

#### Scenario: 新旧历史入口切换

- **WHEN** 新存储与查询完成切换
- **THEN** 记录 tab SHALL 只消费统一事件接口；旧多源拼接和运行JSON回退 SHALL 不可达

#### Scenario: 超大行动的主线与内部过程独立分页

- **WHEN** 同次 Action 产生超过 100 条原始事件或步骤，开始、Human 介入和结算跨越任意读取批次
- **THEN** 主线 SHALL 直接返回已维护的稳定节点与分段，节点内部的步骤和原始事件 SHALL 独立有界续读，SHALL NOT 等所有成员读完才显示该节点
- **AND** 内部成员是否读完 SHALL 不改变节点已接纳的结算事实；没有结算事实 SHALL 标示未记录结束，SHALL NOT 被当作仍在执行
- **AND** 改变原始读取批次大小 SHALL 不改变最终节点身份、关键边界、来源与结果

#### Scenario: 隐藏事件不消耗主线页容量

- **WHEN** 两个主线节点之间存在大量正常 detail 或 hidden 事件
- **THEN** 主线 SHALL 按节点索引读取下一页，SHALL NOT 因原始事件页全被隐藏而要求用户反复加载空主线页
- **AND** 主线无节点且原始事件存在时 SHALL 说明没有主线记录并保留原始事件入口，SHALL NOT 声称没有任何历史

#### Scenario: 步骤成员和执行关联超过单页

- **WHEN** 同一节点的步骤、成员事件或同一执行的关联事件超过单页上限
- **THEN** 各入口 SHALL 提供独立稳定游标和续页，SHALL NOT 截断后冒称完整、返回无界数组或仅因超过 100 条而报错
- **AND** 主线请求 SHALL 不因此预取这些内部页面；详情和续页 SHALL 核验 Project、Change、历史版本及所属节点或执行


### Requirement: 对象事件与回执原子提交

系统 SHALL 在所属 Project 的同一个实际 SQL 事务中校验并提交一次本地业务命令涉及的对象修改、类型化事件、历史序号与命令回执。创建和普通更新入口 SHALL 同样遵守；共享数据库 SHALL NOT 被当作多个独立事务原子的证明。

历史节点摘要、事件成员索引与步骤投影 SHALL 在上述同一实际事务中随原事件增量维护。投影写入失败 SHALL 使本次对象、事件、序号与回执一起回滚；不得另行提交摘要或依赖异步补写获得正常可读性。

#### Scenario: 创建或修改成功

- **WHEN** 合法的 Change 创建、编辑、阶段转换或已绑定 Change 的 Action 更新提交
- **THEN** 对象、历史和原命令结果 SHALL 一起可读；SHALL 在提交后发布内存和通知

#### Scenario: 任一写入失败

- **WHEN** 对象、事件、序号或回执写入任一点失败
- **THEN** 整个事务 SHALL 回滚且原共享事实不变，SHALL NOT 留下部分成功

#### Scenario: 提交后通知失败

- **WHEN** 事务已成功但窗口通知发送失败
- **THEN** 操作 SHALL 保持成功；后续只读查询 SHALL 得到已提交对象与事件

#### Scenario: 本地跨对象提交

- **WHEN** Human resolution、证明接纳、Gate结算或 Rework 修改多个已同库对象
- **THEN** 系统 SHALL 以一次事务保持原业务后置条件，SHALL NOT 继续跨文件补交这些本地结果

#### Scenario: 摘要维护失败回滚整个事实提交

- **WHEN** 节点、成员或步骤投影写入失败，而本次对象、事件、序号或回执已经在事务中暂存
- **THEN** 所有本次写入 SHALL 一起回滚，重新打开 SHALL 只能看到上次完整事实及其投影
- **AND** 重试 SHALL 复用原幂等与事务合约；重复已提交事件 SHALL 不重复产生节点、成员或步骤

### Requirement: 事件记录精确内容且保持不可覆盖

事件 SHALL 保存当时需要阅读的完整字段值或仍可核验的不可变材料引用。当前正文 SHALL 由对象保存；历史 SHALL NOT 引用可变路径或复制凭据、未脱敏工具载荷。除受治理删除外，修正 SHALL 通过新事实及明确替代关系表达。

首次对外发布前，本 Change 明确登记的一次开发期展示历史基线清理 MAY 作为受治理删除的限定例外；它仅清除旧展示事件及其派生索引，业务对象、原决策与命令回执仍 SHALL 保留。新基线以后写入的事实 SHALL 继续遵守不可覆盖要求。

#### Scenario: Draft 保存后继续修改

- **WHEN** 同一 Draft 正文发生多次有效保存
- **THEN** 当前对象 SHALL 显示最后值，历史 SHALL 保留各次真实内容及修订；清空与未修改 SHALL 可区分

#### Scenario: 材料或事件版本不可读

- **WHEN** 历史引用材料缺失、不匹配或事件版本不受支持
- **THEN** 系统 SHALL 返回可定位错误，SHALL NOT 静默替换为当前内容或空历史

#### Scenario: 决策被后续版本替代

- **WHEN** 后续 Definition、Review 或 resolution 替代原决定
- **THEN** 历史 SHALL 保留原依据并标识替代；SHALL NOT 根据时间先后虚构关系

### Requirement: Delete 原子清理历史并保留终态事件

Delete SHALL 复用原清理准入、持久计划与外部核验；仅在清理完成后于一个事务中清除所属旧历史与应清理记录、保留方案对象并置 Cancelled、写唯一 ChangeDeleted、结算请求。删除事件 SHALL 不需要复制方案正文。同一 Project 内共享材料的引用接纳与回收 SHALL 在原材料所有者的同一保护边界内协调，SHALL NOT 依据过期引用快照删除原件；其他 Change 事实与 Project Gate 配置 SHALL 保留。

正常 Delete SHALL 在同一事务中清除旧节点、成员与步骤投影，并随唯一 ChangeDeleted 建立对应节点。仅对本次开发期基线之前已完成且其展示历史已清理的 Delete，原请求重放 SHALL 返回保留的原业务结果而不重建已清理事件或伪造新删除。

#### Scenario: 删除完成

- **WHEN** 允许删除的 Change 已完成全部必要清理
- **THEN** 对象 SHALL 保留原方案，历史 SHALL 仅保留本次 ChangeDeleted；序号 SHALL 不归零

#### Scenario: 清理或最终提交失败

- **WHEN** 外部清理失败或最终SQL收口失败，包括同一 Project 的其他 Change 并发接纳相同哈希的材料
- **THEN** 系统 SHALL 保留原请求与必要恢复依据；最终SQL失败 SHALL 不部分截断历史或乐观Cancelled；其他有效及受保护的待提交材料引用 SHALL 不被误删，重启后仍可核验

#### Scenario: 重复删除与迟到结果

- **WHEN** Delete 已成功后原请求重放或旧执行结算到达
- **THEN** 重放 SHALL 返回同一结果与事件；旧写入 SHALL 被拒绝且历史不得复活；本次开发期基线之前已完成且展示事件已清理的删除 SHALL 只返回保留的原业务结果，不补造事件

### Requirement: Remove 清除内容并收窄完成回执

Remove SHALL 清除已 Cancelled Change 的对象、最后事件、所属历史正文及无其他有效引用的受管材料。完成去重回执 SHALL 只保留必要身份与结果，SHALL NOT 残留完整 ChangeRecord、方案、Review 或恢复输入。

Remove SHALL 在同一原清理边界清除节点、成员及步骤投影，SHALL NOT 通过新摘要接口残留旧正文或复活历史。

#### Scenario: 移除后读取或重放

- **WHEN** Remove 完成后使用旧对象、事件、附件或命令结果入口读取
- **THEN** 系统 SHALL 不再返回被清除正文，原 Remove 请求 SHALL 可得到无内容完成结果

#### Scenario: 移除后的迟到写入

- **WHEN** 旧Action、外部结算或旧页面请求在Remove后到达
- **THEN** 系统 SHALL 拒绝恢复对象、历史流或已清除内容，SHALL 不复用原Change身份

### Requirement: 显式转换保留事实并标识历史缺口

系统 SHALL 在明确停写的转换中按 Project 核对完整对象/回执/恢复集合后发布各项目数据集合；转换 SHALL NOT 执行生命周期恢复或丢弃未完成请求。旧历史只能迁入可证明事实，未知 SHALL 保持未知。切换后 SHALL 无运行双写、自动导入或旧路径回退。

本次明确登记的开发期展示历史基线清理 SHALL 只按 storage-compatibility 的限定来源、范围及原子发布合约执行；它不迁入旧展示事件、不回填原来缺失的 actor 或时间，且 SHALL 保留全部业务、命令与恢复事实。

#### Scenario: 旧资料只有部分历史

- **WHEN** 存量仅含当前快照、最近时间或部分决策回执
- **THEN** 转换 SHALL 保留可证明内容并标识覆盖起点；SHALL NOT 补造阶段、时间、Human确认或因果

#### Scenario: 转换中断或未完成提交

- **WHEN** 转换校验失败、中断或存在无法安全转换的pending请求
- **THEN** 系统 SHALL 拒绝发布新运行库并保留原数据；原请求 SHALL 不因转换被重跑或丢弃

#### Scenario: 转换成功后重新启动

- **WHEN** 完整核验后切换新库并重启
- **THEN** 原对象、revision、幂等结果与外部恢复引用 SHALL 等价，旧运行存储 SHALL 不再被读写

### Requirement: 决策历史复用持久回执并保持不可覆盖
系统 SHALL 从所属权威已持久接纳的 Action resolution、Definition 确认与 Review 决策事实，经 Core 统一历史接口读取决策记录。命令回执 SHALL 保留幂等与恢复责任，界面 SHALL NOT 独立拼接各存储以推导历史。除明确完成的 Delete 或 Remove 清理外，旧 resolution SHALL NOT 被覆盖或删除；修正 SHALL 通过新执行及显式替代关系表达。Review 保存版本 SHALL 标明同一 Candidate 的后续版本替代关系。历史读取 SHALL 验证 Project/Change 归属。

本次开发期基线 MAY 清除旧决策的展示事件副本，但 SHALL NOT 删除或覆盖所属权威中的原 resolution、Review、确认依据或命令回执，也 SHALL NOT 在读取时从这些对象重新补造被清理的展示历史。

#### Scenario: 历史版本再次读取
- **WHEN** Human 多次保存意见或确认后续 Definition，且对应历史未被明确完成的 Delete、Remove 或本次开发期展示历史基线清理
- **THEN** 历史 SHALL 保留各版本及其基础并将旧版本标为非当前；不得把读取操作变成 Accept

## ADDED Requirements

### Requirement: 历史展示映射穷尽覆盖源事件与 Action 类型

Core 的历史投影 SHALL 以真实生产者的 HistoryData 与 ActionKey 封闭类型维护唯一的穷尽映射。源事件映射 SHALL 规定事件承担的事实角色、展示政策、时间类型政策及关联方式；Action 映射 SHALL 明确每种 Action 的默认展示级别与预设时间类型，行动类型、领域和名称 SHALL 复用所属 Action 定义。新增任一源事件类型或 Action 类型而遗漏其映射时，正常构建 SHALL 编译失败；此保证 SHALL NOT 仅覆盖另外手写的类型副本、字符串字典或运行期登记清单。

实现 SHALL 使用无兜底分支的穷尽匹配或具有等价编译保证的总映射，SHALL NOT 以通配分支、默认隐藏、可选条目、强制断言或任意字符串索引绕过完整性。展示级别 SHALL 为 main、detail、hidden 的封闭类型；main 表示主线，detail 表示所属过程明细，无可证明归属时由原始事件入口读取，hidden 表示不进入主线和过程摘要但仍可由原始事件入口读取。hidden SHALL NOT 删除原事件。非 Action 事件 SHALL 保持自身事件类型，SHALL NOT 伪造 ActionKey。

输出时间类型 SHALL 为 instant（瞬时）或 longRunning（长程）的封闭类型。映射 SHALL 按节点职责预先登记时间类型，SHALL NOT 依据单次实际耗时、运行阈值、成败或展示级别动态改型。每个 Action 映射 SHALL 必填时间类型；源事件映射 SHALL 必填固定类型或明确的真实父 Action 类型解析政策，遗漏字段 SHALL 编译失败，SHALL NOT 由构造器默认值、可选字段或前端推断补齐。该预分类 SHALL 不产生预计耗时、预计结束时间或新的运行控制语义。

下表规定当前全部 ActionKey 的默认政策；失败、取消与 Human 介入 SHALL 继续服从本能力的可见性提升规则。表内“系统侧”表示自动执行过程的展示责任，SHALL NOT 覆盖原 ActionActor。全类型政策 SHALL 不改变仅为真实绑定 Change 的行动生产历史的既有范围，SHALL NOT 为未绑定行动补造事件流。

| ActionKey | 可读行动 | 默认展示 | 默认位置 | 时间类型 |
| --- | --- | --- | --- | --- |
| defineChange | 定义 Change | main | 系统侧 | longRunning |
| implementChange | 实施 Change | main | 系统侧 | longRunning |
| verifyCandidate | 验证 Candidate | main | 系统侧 | longRunning |
| approveAndRun | 确认后的启动过程 | main | 系统侧 | longRunning |
| resumeChange | 继续执行 | main | 系统侧 | longRunning |
| acceptChange | Accept 执行过程 | main | 系统侧 | longRunning |
| agentTurn | Agent Turn 内部执行 | hidden | 系统侧 | longRunning |
| previewCapture | 捕获 Preview | detail | 系统侧 | longRunning |
| startPreview | 启动 Preview | main | 系统侧 | longRunning |
| stopPreview | 停止 Preview | main | 系统侧 | longRunning |
| integratePreview | 应用 Preview 修改 | main | 系统侧 | longRunning |
| admitEvidence | 接纳证明的执行过程 | detail | 系统侧 | instant |
| stopAll | 停止执行与运行资源 | main | 系统侧 | longRunning |

下表规定当前全部源事件的默认政策。“Action 政策” SHALL 按对应真实执行的 ActionKey 确定，来源不足时 SHALL 显式保留类型或关联未知的可读记录，SHALL NOT 按名称、临近时间或当前对象补猜。时间类型用于该事件形成的独立节点或表内明确归属的过程；归入已有父节点的事实 SHALL 不改变父节点的预设类型。本次基线之后的 actionStepRecorded SHALL 自带真实生产者记录的 ActionKey，并沿用对应 Action 的预设时间类型；没有历史开始事实时 SHALL 保留未知起点与历史片段，不推断 actor、开始时间或完整执行。步骤 key SHALL 不另建时间政策表。

| HistoryData kind | 默认展示或归并 | 操作责任与内容 | 时间类型 |
| --- | --- | --- | --- |
| importedBaseline | main，中性基线节点 | 原已知状态与历史覆盖缺口 | instant |
| changeCreated | main，小型起点 | 有明确行为来源才标身份，否则来源未知 | instant |
| draftUpdated | detail | 当次字段变化及原来源；不推断为 Human | instant |
| definitionConfirmed | main | 权威 Definition 确认，Human 侧 | instant |
| definitionRevisionRecorded | main；仅清除待处理快照时 detail | 修订内容和状态；只凭明确确认事实标 Human | instant |
| changeStageChanged | main，小型阶段节点 | 系统转换；进入 Running 不等于 Agent 开始工作 | instant |
| executionStateChanged | detail | 系统状态变化；不利结果按统一规则提升 | instant |
| attemptAllocated | main，所属 Attempt 启动过程 | 系统侧 | longRunning |
| attemptBound | detail，归入同一 Attempt 启动摘要 | 系统侧；无可信开始时只展示已记录片段 | longRunning |
| attemptFailed | main | 系统侧，失败 | longRunning |
| attemptRetired | main | 系统侧，退役事实 | instant |
| actionStarted | Action 政策 | 行动起点和真实发起者 | Action 政策 |
| actionStepRecorded | detail，并受 Action 隐藏政策约束 | 同一执行的步骤；失败按统一规则提升；ActionKey 来自本次原事件 | Action 政策 |
| actionSettled | Action 政策，归入对应行动结果 | 原结算状态，不把所有结算显示为成功 | Action 政策 |
| humanAttentionRaised | main | 系统侧，提出阻塞或确认请求 | instant |
| humanDecisionRecorded | main | Human 侧，原始回答与对应执行 | instant |
| reviewSaved | main | Human 侧，原意见、修订与替代关系 | instant |
| evidenceRecorded | main，明确关联时作为所属行动结果 | 材料事实；作者来源只按原记录 | instant |
| evidenceAdmitted | main，明确关联时作为所属行动结果 | 接纳事实；不推断 Human Accept | instant |
| evidenceReviewRecorded | main，明确关联时作为所属验证结果 | 保留原复核来源和结论，不冒称 Human 决策 | instant |
| candidateSealed | main | 系统侧，Candidate 形成事实 | instant |
| proofApplicabilityChanged | main | 系统侧，证明适用性改变及不利事实 | instant |
| gateResultRecorded | main，明确关联时作为所属验证结果 | 系统侧，保留实际结论 | instant |
| effectPrepared | detail，归入同一 receipt | 系统侧，外部操作准备 | longRunning |
| effectSettled | detail，归入同一 receipt | 系统侧，外部结果；失败按统一规则提升 | longRunning |
| acceptRequested | main | 经原准入成立的 Human Accept 请求；不等于 Done | instant |
| acceptStepRecorded | detail，归入同一 command | 系统侧；失败按统一规则提升 | longRunning |
| acceptSettled | main | 系统侧，实际 Accept 执行结果 | longRunning |
| cleanupRequested | main | 原清理请求；来源未证明时保持未知 | instant |
| cleanupStepRecorded | detail，归入同一 request | 系统侧，清理过程 | longRunning |
| cleanupFailed | main | 系统侧，失败 | longRunning |
| changeDeleted | main | 系统侧，已完成删除事实 | instant |

投影 DTO SHALL 保持封闭的节点判别类型、展示级别、时间类型与来源类别。Action 执行摘要节点 SHALL 携带原 ActionKey；新格式步骤事件 SHALL 携带真实 ActionKey；缺少该必填事实或同执行类型冲突 SHALL 由历史 owner 拒绝，SHALL NOT 默认化、借用当前对象补猜或形成无类型执行摘要；可证明的来源、分组身份、时间依据、阶段或结算状态、可读结果与事件引用 SHALL 来自原事件，不由静态表编造。Host 与前端 SHALL NOT 另建源事件筛选、Action 分类或默认角色的平行映射。现存字符串步骤 key SHALL 不被冒称已有新增步骤漏配的编译保证；其通用步骤展示 SHALL 复用现有标签与正文能力。

#### Scenario: 新增源事件漏配

- **WHEN** 开发者向真实 HistoryData 增加事件类型且没有补齐历史展示映射，或某源事件映射遗漏必填时间类型政策
- **THEN** 包含该投影的正常构建 SHALL 编译失败，SHALL NOT 等到运行时才发现或将它默认隐藏

#### Scenario: 新增 Action 漏配

- **WHEN** 开发者向真实 ActionKey 增加行动类型且没有明确其历史展示政策，或某 Action 映射遗漏必填时间类型
- **THEN** 正常构建 SHALL 编译失败；仅更新其他 Action 注册信息 SHALL 不足以通过

#### Scenario: 显式隐藏仍需登记且原件可读

- **WHEN** 已登记的正常 agentTurn 映射为 hidden
- **THEN** 主线与过程摘要 SHALL 按该政策省略它，原始事件入口 SHALL 仍可按原身份读取
- **AND** hidden SHALL 是完整映射的明确结果，SHALL NOT 作为未知类型的默认值

#### Scenario: 存量事件含未知类型或不支持的版本

- **WHEN** 读取的数据含当前程序不能识别的事件类型、Action 类型或版本
- **THEN** 系统 SHALL 返回可定位的结构化读取错误并保留原件，SHALL NOT 强制断言成已知类型、返回空历史或静默隐藏
- **AND** 编译期穷尽保证 SHALL 不被宣称为可处理任意未来持久格式

### Requirement: 历史聚合保留执行身份与关键介入

历史投影 SHALL 仅按原事件引用的 executionId、attemptId、commandId、receiptId 或 requestKey 等已有身份聚合。同类型不同执行 SHALL 保持独立，显式 supersedes 等关系 MAY 作为关联呈现但 SHALL NOT 覆盖原失败、取消或重试事实。步骤 active 到 completed SHALL 在同一执行、同一可证明步骤周期内合并为步骤过程；不同周期和没有可证明起点的片段 SHALL 不被错误配对。

没有 Human 介入、失败、取消、重试、其他主线事件或历史缺口隔断的完整连续成功过程，SHALL 默认聚合为一个结束节点并保留可展开步骤；是否聚合 SHALL 取决于身份、完整性及关键介入，SHALL NOT 取决于单次持续时长或长程 / 瞬时类型。聚合 SHALL 只减少展示节点，不删除事件、推断成功或改变阶段。

所有已结算节点，包括成功、失败与取消，SHALL 统一以真实结束时间作为摘要时间，SHALL NOT 改用开始时间或起止区间。instant 节点 SHALL 只展示结束时间；longRunning 节点 SHALL 额外展示同一过程可比较的真实起止差作为实际耗时。长程执行很快时 SHALL 仍显示耗时，瞬时执行很慢时 SHALL 仍不显示摘要耗时；原始起止 SHALL 可在明细核对。独立瞬时事实 SHALL 使用自身可信发生时间作为节点结束时间，SHALL NOT 因该事实发生而推断所属过程已结束。

未记录结束 SHALL 明确呈现未结算或历史片段，SHALL NOT 单凭未发现结束推断当前仍在执行。已记录结算但缺少结束时间 SHALL 标明“结束时间未知”；长程缺少可靠起止 SHALL 标明“耗时未知”。当前时间、最后进展、其他片段或 recordedAtMs SHALL NOT 用来补造结束或耗时。

主线 SHALL 按节点首次成为主线时的接纳位置保持稳定顺序，并标明可信发生时间；接纳顺序 SHALL NOT 被宣称为跨来源全局因果顺序。后续结算 SHALL 更新仍开放的同一节点及其真实代表事件，不移动该节点。任何新主线节点发布前，历史 owner SHALL 封存先前开放的其他聚合片段；同执行之后再推进时 SHALL 新建后段，SHALL NOT 把介入后的结果提前写入介入之前的片段，也 SHALL NOT 把前段最后进展当作完整过程结束。分段身份 SHALL 由原执行与片段首个来源事件稳定推导；持久摘要保存该派生身份，不新增业务流程身份。

#### Scenario: 瞬时类型统一展示结束时间

- **WHEN** 预设 instant 的 admitEvidence 或独立确认事实已结算，包括成功、失败或取消，以及某次耗时明显长于同类型的通常执行
- **THEN** 节点 SHALL 显示真实结束时间而不显示摘要耗时或起止区间，时间类型 SHALL 保持 instant
- **AND** 聚合范围完整且无关键隔断时 SHALL 只保留一个结束节点；原始事件及时间 SHALL 保持可读取

#### Scenario: 长程类型额外展示实际耗时

- **WHEN** 预设 longRunning 的 defineChange、verifyCandidate 或其他过程已结算，包括很快结束以及失败或取消的执行
- **THEN** 节点 SHALL 统一显示真实结束时间，并在真实起止可比较时额外显示实际耗时，SHALL NOT 改为起止区间或因执行很快而变成 instant
- **AND** defineChange 的连续成功自动步骤 SHALL 在完整且无隔断时聚合为一个结束节点；展开后同一步骤的 active 与 completed SHALL 合为一行过程，沿用父 Action 的预设时间类型

#### Scenario: 未记录结束保持历史片段

- **WHEN** 任一预设类型只记录了开始及部分进展，尚无结束事实
- **THEN** 节点 SHALL 标明“未记录结束”，SHALL NOT 将开始、最后进展或当前时间显示为结束时间，SHALL NOT 展示虚构耗时或成功
- **AND** 未知的当前运行状态 SHALL 不被标成仍在执行；用户 SHALL 能区分“未记录结束”和权威事实明确的执行状态

#### Scenario: Human 介入打断压缩

- **WHEN** 同次执行先提出 blocker、后收到 Human 决策、再形成结算
- **THEN** 主线 SHALL 按已接纳顺序保留请求、回答及后续结果，决策 SHALL 不被收入不可见的内部步骤
- **AND** 两种时间类型及任意实际耗时均 SHALL 不越过该介入压缩；后续已结算节点仍 SHALL 显示结束时间，长程额外显示有依据的耗时

#### Scenario: 同类型重试或并行执行

- **WHEN** 两次 defineChange、verifyCandidate 或其他同类型 Action 具有不同 executionId，或各自过程相互交错
- **THEN** 投影 SHALL 保留各自身份、结果和原顺序，SHALL NOT 按类型或时间相邻合并
- **AND** 已记录的重试或替代关系 SHALL 可查看；并行过程 SHALL 不被画成互为前置条件

#### Scenario: 缺失或不可比较的时间

- **WHEN** 起止发生时间缺失、逆序、来源不可比较，或仅有 recordedAtMs
- **THEN** 系统 SHALL 保留原时间字段并标明发生时间未知或记录时间，SHALL NOT 以接纳时间冒充发生时间计算过程或 Human 等待耗时
- **AND** 预设时间类型 SHALL 保持不变；可信结束时间仍 SHALL 展示，缺失时 SHALL 标明“结束时间未知”；longRunning 的起止不可比较时 SHALL 标明“耗时未知”，SHALL NOT 改型、输出负耗时或补零

#### Scenario: 同一步骤再次执行或缺少起点

- **WHEN** 同一执行中的同名步骤具有不同的已记录开始时间，或只有完成片段
- **THEN** 投影 SHALL 保留可证明的不同周期或片段，SHALL NOT 将前一周期开始与后一周期完成拼成一个步骤
- **AND** 无法证明关联 SHALL 保持未知，不增加新的业务步骤身份或猜测历史

### Requirement: 历史主线筛选保留决定与不利事实

展示映射 SHALL 先给出默认展示级别，再由同一投影边界依据实际事实提升可见性。Human 请求与回答、确认与意见、失败、取消、阻塞、显式重试以及证明拒绝、失效或矛盾 SHALL 保持主线可见；后续成功 SHALL NOT 抹去它们。仅在存在明确关系且主线卡片已经可读地呈现同一事实时 MAY 合并其重复展示，SHALL NOT 仅凭文案或时间相近去重。历史失败 SHALL NOT 被投影为当前阻塞，Human Accept 请求与成功执行 SHALL NOT 被混成一个自动确认。

#### Scenario: 正常明细行动不占据主线

- **WHEN** previewCapture 或 admitEvidence 正常完成且没有独立关键介入
- **THEN** Action 内部开始与步骤 SHALL 遵循 detail 政策，有明确所属行动时展示于过程明细，无明确归属时可由原始事件入口读取
- **AND** 已记录的材料或接纳结果 SHALL 依其自身事件政策展示，SHALL NOT 凭相邻时间附到某次验证

#### Scenario: 隐藏行动出现失败或 Human 请求

- **WHEN** 默认 detail 或 hidden 的行动、步骤或关联结果出现失败、取消、阻塞、Human 介入或不利证明事实
- **THEN** 对应事实 SHALL 提升到主线并显示实际原因或已记录限制，SHALL NOT 被默认政策或完成摘要掩盖
- **AND** 后续重试成功 SHALL 保留原不利事实及其历史身份

#### Scenario: 历史失败与原始决定再次阅读

- **WHEN** 用户阅读已解决的 blocker、已替代的意见或过去的失败
- **THEN** 界面 SHALL 显示原正文、当时状态和当前适用性或替代关系，SHALL NOT 将其显示成新的待处理请求
- **AND** 阅读、展开、筛选及刷新 SHALL 不触发确认、重试、恢复或 Accept

### Requirement: 历史来源投影保留真实操作责任

投影 SHALL 区分实际 Human 介入与系统推进；系统侧 SHALL 保留可证明的 Host 或 Agent 来源，未知 SHALL 保持未知。原 ActionActor 表达的发起身份 SHALL 原样保留，SHALL NOT 被用来把后续自动步骤全部归为 Human，也 SHALL NOT 因 Host 落库而将 Human 决策改为 Host。展示侧别是从事件责任确定的只读布局信息，不是新的业务 actor 或授权事实。

#### Scenario: Human 发起后由系统推进

- **WHEN** Human 发起 approveAndRun、resumeChange 或 acceptChange，而后续步骤自动推进
- **THEN** 已记录的 Human 决定 SHALL 位于 Human 侧，系统执行过程 SHALL 位于系统侧并可查看真实发起者
- **AND** 缺少独立 Human 决定事实时 SHALL 不补造右侧节点，不将进入 Running 当作 Agent 已开始

#### Scenario: 系统提出请求且 Human 回答

- **WHEN** humanAttentionRaised 与 humanDecisionRecorded 引用同一已记录执行
- **THEN** 前者 SHALL 归系统侧，后者 SHALL 归 Human 侧，并按精确执行身份提供关联
- **AND** 只有一方有事实时 SHALL 只展示已有一方

#### Scenario: 创建编辑或旧记录缺少行为来源

- **WHEN** changeCreated、draftUpdated、cleanupRequested 或导入事实没有可证明的行为来源
- **THEN** 投影 SHALL 标识来源未知并采用中性展示，SHALL NOT 根据标题、字段内容、记录顺序或当前 Session 推断为 Human、Agent 或 Host

### Requirement: 物化历史投影由原事件事务维护

原始事件 SHALL 继续是历史事实依据。Core 历史 owner SHALL 在原事件写入事务中确定性维护节点摘要、成员关系与步骤投影，并通过索引直接查询；投影 SHALL 不拥有业务状态、命令准入、重试或恢复权限。读取 SHALL 不修复、重建或补写投影，缺失或不可读的当前格式 SHALL 返回所属结构化错误，不退回逐页扫描原始事件或当前对象拼接。

摘要 SHALL 保持有界，只保存明确的身份、类型、顺序、真实时间、结果及有限可读摘要和来源引用；完整正文 SHALL 按原事件读取。正常事件生产、显式导入的去重写入、Delete 和 Remove SHALL 使用同一维护边界。新 actionStepRecorded SHALL 从本次真实 Action 生产者记录必填 ActionKey；旧展示历史清理后仍可在保留的执行产生后续事实时准确选择政策，SHALL NOT 回填该执行未保留的历史开始或 actor。

#### Scenario: 原始事实和摘要同时可读

- **WHEN** 创建、Action 进展、Human 决策或结算事务提交成功
- **THEN** 原始事件、节点摘要与所需成员及步骤关系 SHALL 一起可读，主线 SHALL 无需读取完整正文或等待后台补写
- **AND** 通知丢失后重新查询 SHALL 得到相同已提交结果，不执行业务恢复

#### Scenario: 基线后的步骤只有类型没有历史起点

- **WHEN** 基线清理前已有的执行在新基线后生产步骤或失败，而新历史中没有对应开始事件
- **THEN** 生产者 SHALL 将真实 ActionKey 写入该新事件，Core SHALL 正确应用展示与时间政策并保留片段、actor 未知及开始时间未知
- **AND** SHALL NOT 从当前 Action 回填历史 actor、时间、已清理步骤或 Human 确认

#### Scenario: 步骤缺少类型或同执行类型冲突

- **WHEN** 新格式步骤缺少 ActionKey、含未知值或与同执行已经接纳的类型冲突
- **THEN** 所属解码或写入边界 SHALL 返回稳定结构化原因，写入失败 SHALL 回滚本次事实与投影
- **AND** SHALL NOT 默认隐藏、猜测类型或静默修复原件

#### Scenario: 投影格式不可读

- **WHEN** 当前格式摘要或成员关系无法由所属读取器正确读取
- **THEN** 读取 SHALL 返回可定位的结构化错误且不修改原事件、业务对象或索引
- **AND** SHALL NOT 使用旧扫描实现、当前 Action 或后台重建冒充正常读取成功

### Requirement: 节点顺序与分页游标不受原始批次影响

每个节点 SHALL 具有由真实组身份与片段首个事件确定的稳定 ID，首次进入主线时固定 orderSequence；后续状态更新 SHALL 只改变该开放节点的事实摘要与 anchorEventId，不改变其排序位置或 ID。普通事件追加 SHALL 不提升 historyVersion，也 SHALL 不使先前有效续页游标失效。主线 SHALL 使用 Project/Change 归属、historyVersion 与严格稳定排序键进行 keyset 分页；每次查询 SHALL 在同一数据库读取快照内返回摘要及 observedLastSequence，不承诺跨页冻结为同一全局快照。

首次出现的新主线边界 SHALL 先封存此前开放的聚合片段；已封存片段 SHALL 不再接纳后续成员、结算结果或时间变化。默认 detail / hidden 片段后来提升为 main 时 SHALL 以触发提升的真实事件序号首次发布，SHALL NOT 插入已翻过的旧位置。Human 事件同时提升其关联片段时，关联片段 SHALL 使用该序号的固定先位、Human 节点使用固定后位；不以字符串 ID 的偶然排序决定先后。主线一经发布 SHALL 不降级、移除、合并改 ID 或重排；正常 Delete、Remove 及本次显式基线清理仍遵守各自清理语义。

失败、取消和其他必须保留的不利结果 SHALL 封存对应片段，后续成功只能成为后段。步骤行 SHALL 按其真实周期首个事件固定身份与分页位置，后续 completed 更新 SHALL 不使其移动或漏页；成员与原始事件 SHALL 按事件序号分页。

#### Scenario: 超过一百条进展后仍是同一节点

- **WHEN** main Action 在无关键隔断时连续产生超过 100 条进展并最终结算，读取期间使用不同页大小
- **THEN** 主线 SHALL 保持同一节点身份和首次发布位置，结算 SHALL 更新其真实代表事件、结果及时间，SHALL NOT 留下旧未结算节点或新增伪结算片段
- **AND** 展开的步骤与成员 SHALL 能独立续读到最后一项而无丢失或重复

#### Scenario: 翻页期间新进展和新节点到达

- **WHEN** 用户已读一页后，已有开放节点发生进展或新的主线节点到达
- **THEN** 旧游标 SHALL 仍可继续读取之后的节点且无重复或漏项，已读节点 SHALL 可按有界身份刷新而不重读全部已加载历史
- **AND** 页面 SHALL 不把多个查询的 observedLastSequence 当作共同快照版本，也不因普通追加强制清空列表

#### Scenario: 隐藏片段延迟提升

- **WHEN** 已产生大量 hidden 或 detail 事件的执行后来失败、取消或收到 Human 请求
- **THEN** 其首次主线位置 SHALL 使用触发提升的事件，先前已读页面 SHALL 不因插入旧位置而漏掉该节点
- **AND** 节点 SHALL 保留真实片段起点与结果；排序位置 SHALL 不冒充执行开始或结束时间

#### Scenario: Human 同事件提升保持稳定先后

- **WHEN** 一条 Human 请求或回答同时令其精确关联的片段首次进入主线
- **THEN** 关联片段和 Human 事实 SHALL 以同序号的固定先后位置发布，分页边界落在两者之间时仍 SHALL 无遗漏或重复
- **AND** Human 之后的执行结果 SHALL 进入后段，不回写 Human 之前已经封存的片段

#### Scenario: 交错执行与失败后成功不覆盖前段

- **WHEN** 不同执行的主线交错，或某执行在失败后又记录成功进展
- **THEN** 新主线边界 SHALL 封存此前片段，后续成员 SHALL 进入对应执行的新片段，原失败、actor、成员和已知时间 SHALL 保留
- **AND** 片段 SHALL 不被当作整个 Action 已结束，缺少该片段自身的可靠起止时 SHALL 不借用其他片段计算耗时

#### Scenario: 读到末尾后新节点可被发现

- **WHEN** 用户已读到当前主线末尾，之后新提交独立 Human 决策或 Action 节点
- **THEN** 原页 SHALL 保留可用于继续读取的尾位置，即使当时没有 nextCursor；active 消费者 SHALL 可从该位置一次有界读取新节点而不重置已读列表
- **AND** 超过页容量时 SHALL 保留手动续页，不循环预取；尚未读到末尾时 SHALL 保留原续页，不跳过未读范围
