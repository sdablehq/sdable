# change-definition/project-plans Specification

## Purpose

规定 Project 如何保存尚未创建 Change 的方案版本，以及 Human 首次确认时如何区分精确版本、正常失效和输入错误。已被接纳的命令可在 Project 范围内恢复原材料。

## Requirements

### Requirement: Project 保留可供确认的方案版本

Project SHALL 按稳定方案身份保存精确正文、指纹、校验来源和准备材料。获准 Agent 一次提交完整方案。创建事务成功时分配方案身份；编辑指定 planId，无需预期旧版本。合法请求按提交次序追加版本，重放按原请求身份返回。Draft 持有独立身份。

采用正式 Sdable 局部声明工作流的方案 SHALL 支持单独提出创建一级 Context，也支持在同一版本提出归属该 Context 的 Capability。创建、编辑和修订方案时，Agent 可在 documents.contexts 中按一级 Context 标识提交完整局部声明原文，与 specs 一起进入版本正文和指纹。有声明或 Spec 差量时，Host SHALL 在该版本固定提交上隔离试归档，回读受影响的完整 Spec，并按适用模型校验整份候选材料的归属和跨域引用。

版本 SHALL 绑定 schema 身份、完整原文及指纹。编辑先核对工作流身份，再校验正文。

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

### Requirement: 首次确认核对人实际看到的版本

Human 的专用确认 SHALL 绑定 Project、方案、版本、指纹及保存命令。首次接纳时 Project 核对已登记、已验证且仍适用的版本。已接纳的命令可按原身份回读，不随最新材料改变。目标或来源非法、原材料不可读、语言不符或 Git 检查失败时 SHALL 保留原文及具体诊断。单纯切换界面或源引用推进且固定提交仍可用，不改变确认基础。

#### Scenario: 有效的版本与随后的编辑

- **WHEN** Human 明确确认展示版本且保存命令先被接纳
- **THEN** Project SHALL 保留原版本、指纹、材料和命令，后续讨论或其他版本不得重定向保存；同一命令携带不同身份或指纹时拒绝。

#### Scenario: 合法版本先被替代

- **WHEN** 输入与已登记且通过验证的版本相符，但在确认读取之前或读取与写入之间该版本已被新版替代
- **THEN** 确认命令 SHALL 返回可辨认的正常状态变化，供确认面重读原方案；不新建保存命令、Draft 或 Action。只有重放已经接纳的同一命令才继续其原保存。

#### Scenario: 输入身份不符或从未具备确认资格

- **WHEN** 请求引用不存在的版本、其他方案的版本、错配指纹或未经验证的材料
- **THEN** 首次确认 SHALL 返回实际拒绝，保留原版本及诊断，不把输入错误报告为版本已替代，也不写入确认。普通消息和 Agent 成功回执不授予确认资格。

#### Scenario: 已保存方案的新版本分别确认

- **WHEN** 已确认的方案此后经授权编辑成功，Human 对新的当前版本发起新的明确保存
- **THEN** Project SHALL 分别保存各命令的精确版本与对应 Change。已接纳的原命令只恢复原保存，同版本另起命令不得重复保存，保存过的方案仍可继续追加版本。切换前已接纳并迁入的历史确认仅回读原版本、关联 Change 和回执，不重启旧 Action。未迁入的旧候选退出正常读写与恢复。重新提交完整正文后按新请求校验。

### Requirement: Project 记录方案写入者的展示关联

Project SHALL 在方案登记时幂等保存仍存在的来源 Session 与方案的展示关联。两者均可关联多项。读取和编辑按同一 Project 的既有角色及工具授权进行；关系仅供展示，不授予权限，也不要求预先关联。会话的对话与方案正文分别读取。

#### Scenario: 另一获准会话接手方案

- **WHEN** Human 让同一 Project 中有方案工具权限的另一普通 Session 编辑指定方案
- **THEN** 成功写入 SHALL 使新会话展示该方案，同时保留其他写入者的入口。拒绝不增加关联。已认证的调用在登记前失去来源 Session 时仍可提交有效版本与回执；没有展示关系的方案继续存在。系统不提供单独解绑入口。

### Requirement: 外部工作流按已声明的文件集提交方案

Project SHALL 通过 documents.files 接收外部工作流的完整材料。每项包含 Change 内相对路径 path 和原文 content；创建、编辑按具体工作流声明的产物路径和必需项校验，登记版本保存整组原文。

#### Scenario: 提交外部工作流的自定义产物

- **WHEN** 外部工作流声明必需的 review.md 并省略 design，Agent 一次提交其完整文件集
- **THEN** 工具 SHALL 接收该版本，允许按原路径回读 review.md；省略 design 符合该工作流的材料契约。

#### Scenario: 文件集不符合声明

- **WHEN** 提交缺少必需文件，或含重复路径、越出 Change 的路径或工作流未声明的路径
- **THEN** 原调用 SHALL 指出具体路径或缺失的产物规则；上个已登记版本继续可读。

#### Scenario: 切换两个外部工作流

- **WHEN** 项目从外部 A 切到外部 B，两者公开的工具定义相同
- **THEN** 工具 SHALL 保持 files 入参；新的编写指引与校验依据来自 B。外部 A 的旧 Plan 仍按原版可读，编辑按精确身份返回失配结果。

#### Scenario: 从外部材料取得工作要求

- **WHEN** 外部方案包含普通产物或兼容 OpenSpec 的原生行为差量
- **THEN** 方案域 SHALL 只从该工作流声明的 specs 产物中，由原生 delta 读取成功的变更派生 R；只有普通文件时产生零个 OpenSpec R，适用 delta 无效时返回解析诊断。
