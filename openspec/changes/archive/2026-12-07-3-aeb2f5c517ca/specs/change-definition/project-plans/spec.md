## MODIFIED Requirements

### Requirement: Project 保留可供确认的方案版本

Project SHALL 按稳定身份保存方案正文、指纹、校验来源与准备材料。获准 Agent 一次提交完整方案；创建成功分配身份，编辑按 planId 追加版本，依事务次序提交并按原请求重放。Draft 单独持有身份。

Sdable 局部声明工作流允许单独提出一级 Context，或同时提交其 Capability。创建、编辑和修订可用 documents.contexts 提交标识与完整声明，连同 specs 纳入同版指纹。Host 在固定提交的隔离工作区检查声明或行为差量，回读完整 Spec，校验整份候选的归属和跨域引用。专项成员先同步草稿指定的确切前序，再试归档本成员；整组审阅使用通过检查的成员版本。

版本 SHALL 绑定 schema 身份、原文与指纹；编辑先核对工作流身份，再校验正文。

#### Scenario: 提交、重放与修正

- **WHEN** 方案候选按其明确目标及固定材料通过结构、语言和 OpenSpec strict 校验并完成登记
- **THEN** 工具 SHALL 返回该方案及本次版本，重放相同请求只返回原结果，同身份不同内容返回冲突；普通聊天或 Turn 成功不能补登记。失败的提交不产生可确认的半稿，内容问题供 Agent 修正，运行或存储失败保留真实诊断。

#### Scenario: 所属方案可独立重读或放弃

- **WHEN** 同一 Project 有多份方案，提交它们的 Turn 结束、Session 归档或临时目录已清理
- **THEN** Project SHALL 保留各方案的版本与材料；对其中一份的编辑只针对该身份，创建另一份有独立身份。已接纳保存的方案不能放弃。其他可放弃方案明确完成放弃后，该方案离开活动集合，拒绝新的编辑，保留历史和原调用结果，其他方案继续可用。

#### Scenario: 按不同条件读取同一方案版本

- **WHEN** 所属 Project 的消费者按单个方案 ID、有限 ID 集合、原 Session 或既有资格条件查询已登记方案
- **THEN** 命中同一版本和同一资格依据时，精确正文、材料与适用性事实 SHALL 一致。Session 集合按稳定创建顺序每个方案返回一项，历史版本在所属方案内读取。缺失或不可访问的目标沿既有权限边界明确处理，不以其他 Project 或旧版材料替代。

#### Scenario: 写入期间基础改变或调用中断

- **WHEN** 对同一方案的两项有效编辑都经过校验
- **THEN** Project SHALL 按实际登记次序保存两个版本，当前指向最后提交的版本。提交前方案已被放弃、该调用已丧失写入准入、已取消或事务失败时不产生新版本；已有正文、原确认及其他方案继续按各自事实读取。首次创建在提交前中断时没有半稿。提交成功后响应丢失按原请求回读。

#### Scenario: Plan 有明确的应用目标

- **WHEN** 登记一份用于创建 Draft 的方案，或针对已有 Change 提交及编辑修订
- **THEN** Project SHALL 区分创建和修订意图，以 Plan 身份、版本和精确来源保存；修订绑定已有目标及准备依据。既有修订工具直接登记该 Plan 及其精确版本。按目标 Change 可读取有资格的版本，提交和编辑只写提案及其关联、回执。

#### Scenario: 旧能力路径通过 strict 后试归档失败

- **WHEN** 新建或编辑的方案通过 strict，归档结果在已退出 Current 的能力路径生成了缺少 Context 声明的目录
- **THEN** 系统 SHALL 返回出错路径和归属问题，供 Agent 修正后重新提交。上一个已登记版本仍可使用。

#### Scenario: 单独提出创建新 Context

- **WHEN** 固定基线中尚无该域，Agent 提交有效声明且 Spec 差量为空
- **THEN** Project SHALL 在预演通过后登记可确认版本；Human 可按该版本看到新增的 Context，审阅其职责、边界、跨域引用及声明原文。

#### Scenario: 在同一方案提出新域和首份行为

- **WHEN** 基线尚无该域，Agent 一次提交有效的局部声明和该域首份 Spec delta
- **THEN** Project SHALL 在预演通过后登记一个版本；Human SHALL 在同一版本看到本次新增的 Context，并在该域下查看所属 Capability 的完整标识和 Spec delta，同时可查阅声明路径与原文。

#### Scenario: 声明或对端缺失

- **WHEN** 新 Spec 缺少所属域声明，或提交的声明引用候选中不存在的对端
- **THEN** Host SHALL 在 Agent 收到的原工具回执中分别指出缺失的声明路径或具体的声明方与对端，供修正重提；此次提交不产生新版本。

#### Scenario: 仅声明变化

- **WHEN** Agent 只修改某个域的声明
- **THEN** Host SHALL 校验该结构变更，Project 将通过校验的声明计入新版本指纹，Human 可按版本读回各自原文。

#### Scenario: 读取和重放已有方案

- **WHEN** 读取已登记且没有 contexts 字段的方案，或重放其已接纳请求
- **THEN** Project SHALL 保留原版本、指纹及回执。

#### Scenario: 按工作流提交完整材料

- **WHEN** Agent 在官方或 Sdable 工作流创建或编辑 Plan
- **THEN** 官方 documents SHALL 接收 proposal、design、tasks、specs；Sdable 增加可选 contexts。已登记版本可回读该工作流要求的全部原文。

#### Scenario: 旧 Plan 与项目选择不同

- **WHEN** 新编辑引用的 Plan 绑定与当前工作流不同，包括两个外部工作流或同名不同摘要
- **THEN** Host SHALL 返回可区分的 schema 不匹配结果、原身份与当前身份，保留原版。Agent 提示切回匹配身份后修改，或经 Human 请求按新工作流另建 Plan；项目设置保持原值。

#### Scenario: 切换时提交或重放

- **WHEN** 项目切换与首次提交发生竞争，或 Agent 重放已经登记的同一请求
- **THEN** 以登记准入为界，先登记的版本 SHALL 保留原绑定；切换先成时，持旧准备依据的新写入返回刷新提示。已接纳请求按原身份和内容回读原回执。

#### Scenario: 回读切换前的版本

- **WHEN** 重启后读取已有 Plan，或历史版本缺少可核实的 schema 身份
- **THEN** 原正文、原指纹及回执 SHALL 可按原格式读取。已有精确证据可确定编辑依据；依据不可确定时返回原因，并可按当前工作流另建方案。

#### Scenario: 依赖前序新规范的专项成员

- **WHEN** A 在新 Context 新增 R，创建 B 的请求指定专项草稿及前序 A，并提交对 R 的 MODIFIED 差量
- **THEN** 在 A 的确切版本上回读 B 修改后的 R，原子提交成员版本、归属、前序和检查依据；缺少前序导致找不到 R 时返回诊断，已有成功版本仍可使用。