## MODIFIED Requirements

### Requirement: Definition 候选经 MCP 校验登记后才可确认

具备既有方案工具的 Project Session 收到 Human 的方案任务后 SHALL 通过当前 Agent 的完整 create／edit 提交候选。Host SHALL 绑定所属 Project、真实调用与精确材料，复用 DefinitionReviewBundle、语言、目标和 OpenSpec strict 校验，并由 Project 原子登记版本。工具沿用现有发布入口。已接纳的调用可指定同项目内任意有效方案。仅成功完成校验和登记的候选 SHALL 获得首次确认资格。既有 Draft／Running／Ready SHALL 继续使用专用修订提案和确认规则。

一次工具调用 SHALL 决定一次候选提交，不依赖后续聊天 Turn 成功结算。候选登记、Human 专用确认与正式保存 SHALL 保持分离；旧会话候选的提交、读取、确认和保存恢复 SHALL 退出正常业务。聊天渲染仅供阅读，不得凭合法 JSON、完整围栏或成功 Turn 创造确认资格。只有已经进入 Project 方案所有者的版本和确认 SHALL 参与当前方案读取和保存。历史文本 SHALL 不得补登记。

新接纳来源 SHALL 按「完整方案由 Project 原子登记」持久保存精确 bundle、材料和调用回执。首次确认 SHALL 按「Project 方案保存绑定精确版本和命令」核对资格。

#### Scenario: 有效候选即时得到登记回执

- **WHEN** 已认证且已获提供方案工具的 Project Session 提交完整 create／edit 请求，材料、语言、目标与 OpenSpec 校验均通过且持久提交成功
- **THEN** MCP SHALL 返回 isError=false 和精确 proposal 引用，确认面 SHALL 从该持久候选展示待确认状态
- **AND** 请求 SHALL 不等待 Human，也不创建正式 Definition、冻结 Requirement、推断确认或执行 Change

#### Scenario: 内容拒绝直接返回可修正问题

- **WHEN** 候选字段、语言、目标准入或 OpenSpec 内容未通过已有检查
- **THEN** 工具 SHALL 返回 isError=true、组织后的原因和结构化 issues，不登记可确认候选且默认不上报系统故障
- **AND** 当前 Agent SHALL 从工具结果直接接收诊断、修正并再次提交

#### Scenario: Agent 收到方案工具的所有 OpenSpec 错误

- **WHEN** 方案准备、创建、编辑或修订中的 OpenSpec 调用未成功，包括指引、严格校验、Requirement 提取、命令启动、执行或响应解析失败
- **THEN** 通道可用时工具 SHALL 向 Agent 返回 isError=true、具体原因、可用的结构化 issues 和上游诊断；仅有退出状态时 SHALL 保留该状态。校验或准备失败 SHALL 不登记候选
- **AND** 所属操作明确证明的文档检查拒绝 SHALL 只返回调用反馈；CLI 缺失、启动失败、畸形依赖响应及未分类执行故障 SHALL 沿原异常身份旁路报告。拒绝伴随清理失败 SHALL 保留原内容原因及处理故障。分类 SHALL 依据操作契约和实际结果，不能由章节名、报错文案或退出码单独决定

#### Scenario: 校验或登记运行异常

- **WHEN** OpenSpec 调用之外的精确材料读写、资源清理或候选持久登记失败
- **THEN** 工具 SHALL 返回真实异常及其 Agent 投影并旁路报告，不伪造文档不合格或可确认成功
- **AND** 失败 SHALL 不留下部分 proposal；已提交但响应丢失时 SHALL 沿原身份核对结果

#### Scenario: 同一身份重放及不同内容冲突

- **WHEN** 原工具请求被重复交付，或同一请求身份携带不同候选内容
- **THEN** 相同身份与内容 SHALL 返回原登记结果且最多登记一次；不同内容 SHALL 明确拒绝
- **AND** Agent 修正后新的提交 SHALL 使用新的真实调用身份，并沿所属方案追加版本

#### Scenario: 修订草稿与确认并发

- **WHEN** 同一方案的新版登记与对旧当前版的首次确认并发
- **THEN** 若新版先登记，旧版 SHALL 拒绝新确认；若旧版确认先接纳，已接纳命令 SHALL 保持原版本、材料和回执，完整通过校验的 edit 仍可登记新版
- **AND** 系统 SHALL 在 Project 提交边界确定顺序，不把确认重定向到新版、不推断新的 Human 决策

#### Scenario: 聊天和 Turn 终态不能补造登记

- **WHEN** Agent 只在聊天输出完整或不完整 Review，或工具成功登记后其聊天 Turn 中断
- **THEN** 仅聊天文本 SHALL 保持可阅读但没有新确认资格；已持久登记候选 SHALL 不仅因随后 Turn 中断而失效
- **AND** 读取旧聊天 SHALL 不执行候选提交；真实材料失效与明确替代仍按原权威事实处理

#### Scenario: 工具来源登记不伪造聊天成功

- **WHEN** Host 在真实且获准的 Agent 调用中完成候选校验并持久接纳工具提交，随后请求重复交付、来源聊天中断或应用重新读取
- **THEN** 候选 SHALL 依其持久工具来源和原请求身份回读，不要求或伪造 completed AssistantTurn；同身份不同内容 SHALL 拒绝
- **AND** 缺少可信调用身份 SHALL 不登记且保留接线异常；sidecar 重启后的新命名空间 SHALL 不冒充旧调用身份

#### Scenario: 真实 Agent 完成修正闭环

- **WHEN** 支持的真实 Provider Agent 提交不合格候选并接收工具原因，随后修正为有效内容
- **THEN** Agent SHALL 从同一工具结果理解问题并取得成功登记回执，Human SHALL 只确认已验证的精确候选
- **AND** 每个声明支持的 Provider SHALL 单独验证该闭环，fixture 或某一个 Provider 结果 SHALL 不代替其他 Provider 证据


### Requirement: 创建方案时分配稳定身份并关联最新版本

Human 明确请求创建或编辑完整方案后，Project SHALL 持久拥有稳定方案 ID。create 与 edit 的写入者展示记录 SHALL 遵循「已接纳的写入决定方案在会话中的展示关联」。

普通讨论、页面打开和历史读取 SHALL 不创建方案身份。

同一 Session MAY 持久关联多个方案。create SHALL 在无 planId 时建立新的独立方案并返回其 ID；edit SHALL 必须携带 planId，只在该方案下追加版本。对该方案的重复准备、正文修订、校验重试和重新进入 SHALL 使用同一方案 ID，不新增并行方案入口。方案 ID SHALL 不从 Session ID、标题、临时路径或内容哈希推导，也 SHALL 不被当作 Change ID、提交版本身份或执行身份。

create 结果 SHALL 返回新方案 ID；edit、回读及确认 SHALL 使用该 ID 和精确请求目标。Host SHALL 自行绑定所属 Project、Session、精确材料和执行身份。无权、缺失或不符的目标 SHALL 明确拒绝，不静默重定向。

创建方案身份 SHALL 不创建 Core Draft、Definition、Requirement、Human 确认或实施许可。Draft／Running／Ready SHALL 共用既有修订提案身份和专用工具，不为任何阶段叠加第二套方案实体。

#### Scenario: 明确准备时建立一个方案身份

- **WHEN** 一个已认证且已获提供方案工具的 Project Session 提交通过校验的明确 create 且未提供 planId
- **THEN** Core SHALL 持久建立一个方案 ID 并由 create 结果返回，后续相同请求的核对 SHALL 返回同一身份
- **AND** Session 已有其他方案 SHALL NOT 阻止 create；材料准备失败 SHALL 保留真实诊断，不产生可确认的半稿

#### Scenario: 修订与重新进入保持身份

- **WHEN** 同一方案重新 edit、提交修订、修正校验问题或在重启后回读当前内容
- **THEN** 该方案的 ID SHALL 保持，各次提交仍有独立版本和精确材料；界面 SHALL 在一个方案入口下列出该方案的最新内容，历史版本仅供对比
- **AND** 同一 Session create 另一个方案 SHALL 被允许并返回独立 planId；同一方案的成功 edit SHALL 原子追加版本，不自动合并正文

#### Scenario: 错误目标或过时版本被拒绝

- **WHEN** edit 缺少 planId、指向其他 Project 的方案或指向已放弃方案
- **THEN** Core SHALL 拒绝该请求，保留原方案、调用方输入及具体冲突原因
- **AND** SHALL 不以方案数量或最近使用为由忽略错误 ID，也不扩张当前 Session 的读取或写入权限

#### Scenario: 真实 Agent 使用返回的目标身份

- **WHEN** 真实 Provider 的来源 Agent 通过 create 取得方案 ID，随后对该方案发起 edit，接收不合格候选的诊断并修正提交
- **THEN** Agent SHALL 能沿同一方案 ID 完成回读与修正，取得精确版本的登记结果；不需要自行计算 ID、commit 或同步另一套方案状态
- **AND** 丢失必需 ID 或使用错误 ID SHALL 得到明确可修正的目标诊断，不产生第二个方案或误写当前稿

### Requirement: 方案确认绑定实际展示版本

历史事实 SHALL 仅用于内部核对及当前修订必要的精确比较基础，不提供历史浏览、历史锚点或旧版本切换。每次可读候选 SHALL 继续使用独立提交身份保存精确正文、fingerprint、准备材料和校验事实，方案 ID 在版本变化时 SHALL 保持；方案只展示最新版本，历史版本 SHALL 保留用于同一方案内的修订对比。Human 确认与保存 SHALL 同时关联方案 ID 和实际展示的精确版本，不能仅凭方案 ID 采用最新正文。

已接纳的保存 SHALL 保留原绑定。

#### Scenario: 确认保持展示版本

- **WHEN** Human 确认已展示的方案版本，而确认前该方案出现较新提交或定向修改
- **THEN** Core SHALL 按原精确版本及既有适用性规则接纳或拒绝，不自动替换为最新版本
- **AND** 已持久接纳的保存 SHALL 继续绑定原版本、材料及命令，不因稳定 ID 或后续修订被改写

### Requirement: 方案按保存和放弃事实判定后续编辑与操作重放

会话关联只决定展示范围；Turn 结算、失败、Session 归档或关联变化 SHALL 不创建、替换、退役或删除方案。

已放弃的方案 SHALL 拒绝 edit 并退出 active 集合，保留原记录和历史版本。保存接纳 SHALL 只关闭对应版本的新确认资格，后续 edit SHALL 在原 planId 下追加独立版本。

#### Scenario: 已完成调用在终态后只重放原结果

- **WHEN** 某次 create 或 edit 已完成，随后方案放弃，再次交付同一认证调用身份与相同内容
- **THEN** Host／Core SHALL 只核对并重放原结果，不新增方案、准备或候选版本，不重新开放该终态方案
- **AND** 新调用的终态 edit SHALL 拒绝，同身份不同内容 SHALL 拒绝；结果未知 SHALL 先核对原请求，不猜测成功或创建替代请求

#### Scenario: 终态方案拒绝编辑并引导新建

- **WHEN** Agent 或 Human 对已放弃的方案发起 edit
- **THEN** Host／Core SHALL 返回结构化拒绝，说明该方案已处于终态，不新增版本、不改变已接纳保存或放弃事实
- **AND** Session SHALL 能通过 create 建立新的方案 ID；历史版本仍可读取和对比

#### Scenario: 放弃方案排除完成判定

- **WHEN** Human 对非终态方案明确放弃
- **THEN** Core SHALL 持久记录放弃事实，并将该方案从 Session 的 active 方案集合和入口完成判定中排除
- **AND** 原方案、版本、材料及历史 SHALL 保留并可按 ID 读取；已接纳保存的方案 SHALL NOT 被放弃

#### Scenario: 放弃取消保持精确执行归属

- **WHEN** 用户放弃某个可放弃的 Project 方案，且同一 Session 还关联其他方案
- **THEN** 已放弃的方案 SHALL 退出活动集合并拒绝迟到编辑，其他方案仍可操作；实际材料由原资源 owner 独立核验和回收

#### Scenario: Turn 与 Session 结算不影响方案

- **WHEN** 方案创建或编辑所在的 Turn 失败、中断或结算，或来源 Session 归档
- **THEN** 已创建方案及其版本 SHALL 按所属 Project 保留，SHALL NOT 因 Turn／Session 生命周期自动退役、删除或替换
- **AND** 展示关联不可用时 SHALL 明确不可展示，不静默删除或串用另一 Session 的方案

### Requirement: 完整方案经工具校验后登记到草稿插槽

Project 的完整方案 SHALL 通过直接 create／edit 校验并在所属方案登记。Host SHALL 使用一次提交绑定的精确材料、隔离临时目录和现有 OpenSpec strict 校验运行时。只有完整校验和登记成功才产生该次可确认版本。方案提交 SHALL 不创建正式 Change 或 Human 确认。

#### Scenario: JSON 合法但 OpenSpec 非法

- **WHEN** 候选结构可读取，但 OpenSpec 文档未通过校验
- **THEN** Host SHALL 返回不合格结果及真实诊断，并将失败关联该次提交；失败提交 SHALL 不产生方案版本
- **AND** 首次失败 SHALL 不产生半稿，编辑失败 SHALL 保留原版本及其既有资格

#### Scenario: 校验成功后确认精确内容

- **WHEN** 完整候选通过相同材料和运行时下的 strict 校验，并完成持久登记
- **THEN** 工具 SHALL 返回该次提交成功结果，界面 SHALL 展示同一份内容并允许 Human 明确确认
- **AND** 确认资格 SHALL 依据提交事实成立，不等待生成 Turn 结束；之后的普通回复、Provider 失败或 Turn 中断 SHALL 不单独撤销它
- **AND** 校验、展示、确认和保存 SHALL 绑定相同文档及材料，不让 Agent 在校验后重新输出另一份正文充当结果

#### Scenario: 校验环境或材料不可用

- **WHEN** 精确材料无法读取，或校验器启动、运行、结果读取失败
- **THEN** Host SHALL 返回区别于文档不合格的结构化错误，不宣称校验通过或要求 Agent 盲目改写正文
- **AND** 当前内容和真实失败 SHALL 保留，重试 SHALL 使用原材料；源分支推进 SHALL 不使系统静默切换基础

#### Scenario: 合法的无 Spec 差量方案

- **WHEN** 候选确无 Spec 行为差量且 specs 为空
- **THEN** Host SHALL 复用项目既有无差量声明和校验规则，不为通过流程伪造 Requirement

#### Scenario: 重复提交及结果未知

- **WHEN** 同一工具提交被重复投递，或处理成功后响应丢失
- **THEN** Host SHALL 依据实际调用身份核对并重放原持久结果，同一提交 SHALL 最多登记一次
- **AND** 相同身份携带不同内容 SHALL 被拒绝；结果未知 SHALL 先核对，不新建重复方案或假定成功

#### Scenario: 迟到结果与并发替换

- **WHEN** 校验结果返回时，方案已放弃或项目关闭已停止该提交的写入准入
- **THEN** Core SHALL 拒绝该次登记并保留已接纳的保存与版本；无需通过预期旧版本决定合法 edit 的顺序。

#### Scenario: 旧正文入口与历史方案

- **WHEN** 新聊天或 Provider 历史含旧的方案代码块，或旧未确认方案没有真实前置校验记录
- **THEN** 系统 SHALL 不从文本自动登记、补造校验成功或授予确认。用户可通过现行入口重新提交完整方案
- **AND** 旧会话保存入口 SHALL 不可达

### Requirement: 方案关联与版本事实由所属项目库保存

稳定方案身份、已登记版本、材料 commit、Human 确认和保存回执 SHALL 由所属 Project 库保存。Project 的单项、有限批量及按 Session 展示的读取 SHALL 返回同一方案事实，不从聊天正文或运行目录重建。Session 的多对多展示关联 SHALL 单独保存，只决定入口。方案权限与持久生命周期不依赖该关系。材料引用和临时资源身份 SHALL 分别保存。

#### Scenario: 临时目录回收后仍可读方案

- **WHEN** 本次准备或校验的临时目录已经回收，Human 重新打开方案或 Agent 按 ID 回读
- **THEN** 系统 SHALL 从所属项目库返回原方案、精确版本和适用性事实，并保留原材料 commit
- **AND** SHALL 不重跑校验、从聊天重建正文或要求恢复临时目录才能阅读

#### Scenario: 单条与批量筛选使用同一事实

- **WHEN** 所属项目消费者分别按单个 ID、有限 ID 集合或 Session／现有资格条件查询
- **THEN** 返回的同一方案版本、材料及资格 SHALL 一致；缺失和无权访问的目标 SHALL 沿既有边界明确处理
- **AND** 按 Session 查询 SHALL 返回多个方案条目并支持选择；SHALL 不跨项目、不把历史版本展开为独立方案条目

#### Scenario: 材料与运行身份分别保留

- **WHEN** 同一方案的两个提交使用不同的合法准备材料，或多次校验使用不同临时工作区
- **THEN** 每个提交 SHALL 保留自己的准备 commit 和来源，资源执行 SHALL 引用所属提交或准备请求
- **AND** 新提交或临时分支变化 SHALL 不覆盖旧提交的材料，也不将临时 sourceRef 解释为用户选定的目标分支

#### Scenario: 同一 Session 多方案列表

- **WHEN** 一个 Session 关联多个方案，查询返回其方案集合
- **THEN** 每个方案 SHALL 以一个条目返回，按其稳定创建顺序排列，并只带最新版本的内容或其明确不可读状态
- **AND** 已放弃方案 SHALL 从 active 集合排除但保留历史读取；已接纳保存的方案 SHALL 仍可编辑；历史版本 SHALL 仅在所属方案内可对比

#### Scenario: 方案独立于 Session／Turn 生命周期

- **WHEN** Turn 失败、结算或 Session 归档后重新读取方案
- **THEN** 方案记录、版本、材料和保存回执 SHALL 按所属 Project 保留，不因 Turn／Session 生命周期被删除、退役或替换
- **AND** 来源 Session 删除后 SHALL 保留方案、已接纳命令与回执。跨 Project 操作 SHALL 拒绝

## ADDED Requirements

### Requirement: Project 方案保存绑定精确版本和命令

Project 方案在保存接纳后 SHALL 保持可编辑。首次确认 SHALL 绑定当前通过校验的精确版本、fingerprint 和 commandId。每个版本 SHALL 最多新接纳一次保存，不影响同一 planId 的其他版本。保存、执行 owner、Change 创建回执和恢复 SHALL 使用该命令的身份。已持久接纳的命令 SHALL 始终绑定原版本和原 Change。Human 确认、放弃、精确资格、结果读取和重试 SHALL 按 Project 和业务目标定位，不依赖 Session 或聊天记录。历史确认 SHALL 保留实际记录。已保存方案的放弃限制维持原规则。

#### Scenario: 修订后独立确认

- **WHEN** Human 已确认保存当前版本，随后明确要求编辑该方案并确认通过校验的新版
- **THEN** 系统 SHALL 沿原 planId 追加新版，按新命令接纳其保存，并保留旧命令及其原 Change
- **AND** 界面 SHALL 对最新版显示其自身的确认和结果，并在已保存后保留修订入口

#### Scenario: 迟到确认和已有命令重放

- **WHEN** 已接纳的命令重试，或同一命令身份携带不同方案、版本或 fingerprint，或新命令尝试确认已替代或已接纳的版本
- **THEN** 只有输入一致的原命令 SHALL 重放原状态或继续原保存；其他请求 SHALL 被拒绝且不创建新命令或 Change

### Requirement: 完整方案由 Project 原子登记

完整方案 SHALL 由所属 Project 持有。Agent SHALL 通过一次 create 或 edit 提交完整方案。Host SHALL 在既有材料与 OpenSpec 校验通过后，原子写入版本、当前指针和持久回执。方案、版本和回执 SHALL 不依赖 Session、Turn 或计划生成执行；关联事实另行保存。已登记版本的 Human 确认 SHALL 继续绑定实际审阅的精确版本。

#### Scenario: 一次完整提交后才有版本

- **WHEN** 获准 Agent 提交一份完整的新方案
- **THEN** Host SHALL 在校验通过且事务提交后返回 planId 与版本，展示关联按「已接纳的写入决定方案在会话中的展示关联」登记

#### Scenario: 校验失败或提交前中断

- **WHEN** 内容不完整、校验失败或提交前中断
- **THEN** Host SHALL 保留具体失败并不建立新方案或新版本，编辑前存在的可读版本 SHALL 保留

#### Scenario: 已提交但响应丢失

- **WHEN** 第一次提交已提交且调用方以同一请求身份和内容重试
- **THEN** Host SHALL 返回原回执，不增加方案或版本

### Requirement: 已接纳的写入决定方案在会话中的展示关联

Project SHALL 保存 Session 与方案的多对多展示关联。每次 create 或 edit 成功登记 SHALL 在来源 Session 仍存在时幂等记录展示关联。已认证的调用在登记期间失去来源 Session 时，项目仍 SHALL 保存有效版本与回执。系统 SHALL 不提供独立关联或解除命令。授权、方案归属和写入 SHALL 不以关联作为准入条件；关联变化、Session 结束、归档和删除 SHALL 不修改已登记的方案内容与回执。

#### Scenario: 同项目不同来源编辑同一方案

- **WHEN** 同 Project 的 Session A 创建方案，Human 让尚未关联的 Session B 编辑同一方案
- **THEN** 有效编辑 SHALL 保留 A 的关联并使 B 展示同一个 planId；被拒绝的写入 SHALL 不增加关联。重复交付 SHALL 返回原结果。零关联方案 SHALL 保留，无须另设入口

## REMOVED Requirements

### Requirement: 方案生成由所属方案的独立执行完成

**Reason**: 完整方案改为当前 Agent 直接提交。独立生成执行、停止和结果交接退出正常路径。

**Migration**: 首发从当前 Project 布局开始，开发期独立执行不导入。
