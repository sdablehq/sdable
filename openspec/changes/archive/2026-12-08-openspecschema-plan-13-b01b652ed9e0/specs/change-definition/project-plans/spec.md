## REMOVED Requirements

### Requirement: Project 保留可供确认的方案版本

**Reason**: 原综合条款包含版本生命周期、schema 材料契约和 Sdable 候选校验三个责任。
**Migration**: 「Project 按版本登记和回读方案」、「Plan 按精确 schema 绑定发布工具与登记材料」、「Sdable 方案按版本校验 Context 与专项前序」共同承接原条款及其全部行为，场景归属见 design。

## ADDED Requirements

### Requirement: Project 按版本登记和回读方案

Project SHALL 按稳定身份保存方案正文、指纹、校验来源与准备材料。获准 Agent 一次提交完整方案，创建成功分配身份，编辑按 planId 追加版本，按事务次序提交并按原请求重放。Draft 单独持有身份。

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

#### Scenario: 按登记版本回读和重放

- **WHEN** 读取或重放既有方案，包括没有 contexts 字段、缺少可核实 schema 身份或项目已切换工作流的版本
- **THEN** Project SHALL 按登记版本回读原文和指纹，已接纳请求返回原回执。编辑历史版本使用可核实的原身份；身份无法核实时说明原因，可按当前工作流另建方案。

### Requirement: Plan 按精确 schema 绑定发布工具与登记材料

Project SHALL 以同一已解析 schema 修订发布 MCP 创建、编辑工具的材料格式并校验首次提交。版本绑定 schema 身份、原文与指纹。编辑先核对工作流身份，再校验正文；退役选择在工具发布时报告不可用。

#### Scenario: 按工作流提交完整材料

- **WHEN** Agent 使用已发布的 Plan 工具创建或编辑方案
- **THEN** MCP SHALL 以已解析 schema 修订生成输入格式，Host 以同一修订校验首次提交，登记版本保存精确绑定及全部原文。官方工作流接收 proposal、design、tasks、specs；正式 Sdable 工作流另接收可选 contexts；外部工作流按该修订声明的必需项和路径接收 files。

#### Scenario: 旧 Plan 与项目选择不同

- **WHEN** 新编辑引用的 Plan 绑定与当前工作流不同，包括两个外部工作流或同名不同摘要
- **THEN** Host SHALL 返回可区分的 schema 不匹配结果、原身份与当前身份，保留原版。Agent 提示切回匹配身份后修改，或经 Human 请求按新工作流另建 Plan；项目设置保持原值。

#### Scenario: 切换时提交或重放

- **WHEN** 项目切换与首次提交发生竞争，或 Agent 重放已经登记的同一请求
- **THEN** 以登记准入为界，先登记的版本 SHALL 保留原绑定；切换先成时，持旧准备依据的新写入返回刷新提示。已接纳请求按原身份和内容回读原回执。

#### Scenario: 退役的项目选择

- **WHEN** 项目配置保留已退役的 Sdable schema，Session 请求发布 Plan 工具
- **THEN** Host SHALL 报告该工作流不可用并保留项目选择。

### Requirement: Sdable 方案按版本校验 Context 与专项前序

Sdable 工作流 SHALL 支持单独提交一级 Context 或同时提交其 Capability。创建、编辑和修订可用 documents.contexts 提交标识与完整声明，与 specs 纳入同版指纹。Host 在固定提交的隔离工作区检查声明或行为差量，回读完整 Spec，校验整份候选的归属与跨域引用。专项成员先同步草稿指定的确切前序，再试归档本成员；整组审阅使用通过检查的成员版本。

#### Scenario: 试归档后的 Context 归属与引用校验

- **WHEN** 方案通过 strict 后，试归档产生的能力路径缺少所属 Context 声明，或候选声明引用不存在的对端
- **THEN** Host SHALL 在原工具回执中指出缺失的声明路径或具体声明方与对端。修正后可重新提交；本次失败不登记新版本，上一版仍可使用。

#### Scenario: 按版本登记 Context 声明

- **WHEN** Agent 单独新增一级 Context、同时提交新 Context 和首份 Capability，或只修改已有局部声明
- **THEN** Host SHALL 校验整份候选的归属和引用。预演通过后，Project 将声明和同批 Spec 计入同一版本指纹。Human 可按版本读回声明原文、职责、边界和跨域引用，以及同批 Capability 的完整标识和差量。

#### Scenario: 依赖前序新规范的专项成员

- **WHEN** A 在新 Context 新增 R，创建 B 的请求指定专项草稿及前序 A，并提交对 R 的 MODIFIED 差量
- **THEN** 在 A 的确切版本上回读 B 修改后的 R，原子提交成员版本、归属、前序和检查依据；缺少前序导致找不到 R 时返回诊断，已有成功版本仍可使用。
