## MODIFIED Requirements

### Requirement: 可信 Evidence 控制 Requirement 满足状态

系统 SHALL 保留 Evidence 与 Binding 的真实来源、材料基础、适用性及历史接纳事实。Requirement 的当前结论 SHALL 由 Host/Core 从当前适用的正式 Requirement 复核投影为且仅为“未验证”“未通过”“已通过”：没有当前适用的有效结论为未验证，正式否定为未通过，正式支持为已通过。已观察到的实现失败与尚缺真实观察 SHALL 在具体理由中区分，SHALL NOT 为此增加第四种 R 状态或复核运行状态。

R 结论 SHALL 与 Change Stage、独立 Codebase 结论及单条 Evidence 的来源事实分开。开始、查询、结束或失败的 reviewer Session SHALL NOT 来回重置仍适用的 R 结论。未经独立复核的 Agent 报告、Host 观察、历史 Human 接纳、材料数量或 Human Accept SHALL NOT 自行变成新一轮 R 通过；它们 SHALL 保留各自的来源与可审计含义。R 未验证或未通过本身 SHALL NOT 阻止满足独立代码复核与其他条件的精确 Candidate/Ready。

#### Scenario: Agent 报告是唯一 Evidence

- **WHEN** Requirement 只有未经当前有效独立复核的 Agent 报告
- **THEN** Requirement SHALL 为未验证，Agent 来源 SHALL 保留
- **AND** Candidate 与 Ready SHALL 按独立代码复核及其他权威条件判定，不将该 R 状态作为全量证明门禁

#### Scenario: 可信观察满足 Requirement

- **WHEN** 当前材料具有 Host 观察或历史 Human 接纳，且独立 reviewer 正式确认这些观察共同支持该 Requirement
- **THEN** Requirement SHALL 为已通过，Evidence 的原始来源及接纳事实 SHALL 保留
- **AND** 这些事实 SHALL NOT 被解释为 Human Accept，也不得跳过本轮 Codebase 复核

#### Scenario: Agent 提议不能自证满足状态

- **WHEN** Agent 或 AgentReport 提议 Binding
- **THEN** 系统 SHALL 保留依据、限制和 Agent 来源，不自动产生 R 通过
- **AND WHEN** 当前适用的正式复核给出支持结论
- **THEN** R SHALL 仅在该复核记录的精确输入上为已通过，不改写 Evidence 来源

#### Scenario: Binding 不完整、不可信或过时

- **WHEN** Requirement 只有未绑定、未复核、缺少适用说明或来自旧基础的材料
- **THEN** 系统 SHALL 按当前适用性组织材料；旧基础关联只保留在既有历史记录，不进入当前 R 材料列表；没有当前适用正式结论时 R 为未验证，正式判定证明不足时 R 为未通过并保留具体理由
- **AND** 旧材料或旧结果 SHALL NOT 为新材料提供 R 通过或 Codebase 通过资格；R 缺口本身不自动形成 Human blocker

#### Scenario: 当前基础上的可信 Binding 符合条件

- **WHEN** Binding 适用且匹配当前基础，具有 Host 或历史 Human 来源
- **THEN** 该事实 SHALL 仅属于其实际绑定 Requirement；独立 reviewer MAY 将其与其他材料共同判断
- **AND** 来源可信 SHALL NOT 自动满足未绑定 Requirement，亦不得代替独立 Codebase 复核

#### Scenario: 三态与复核运行相互独立

- **WHEN** 当前有效 R 结论为否定或支持，随后 reviewer Session 开始、停止、重试或查询
- **THEN** 仍适用的结论 SHALL 保持未通过或已通过；运行活动 SHALL 仅由 Session/Turn 表达
- **AND** 输入真实变化导致结论不再适用时 SHALL 投影未验证并保留历史，而不是因活动状态反复清空结论

#### Scenario: 证明不足与实现失败分别解释

- **WHEN** 正式 R 否定来自缺少原生观察，或来自已观察的实现失败
- **THEN** 两者 SHALL 均显示未通过，并由原正式理由明确分别说明缺少的观察或实际失败
- **AND** 缺观察本身 SHALL NOT 变成代码缺陷；已观察的实现缺陷 SHALL 同时进入本轮 Codebase 复核

### Requirement: Human 接纳与 Human Accept 保持独立

系统 SHALL 保留历史 Human EvidenceBinding 接纳的来源、适用性、材料基础和选择范围；历史接纳 SHALL NOT 被改写为 Human Accept 或本轮独立代码结论。系统 SHALL 删除“确认 Evidence”独立操作及其专用可达调用链，不再通过单条或 Requirement 批量确认把当前 R 改为通过。当前 Evidence/Binding 模型、提交与读取 DTO、投影、UI、重置及信任判断 SHALL 删除 admission 字段和 AgentProposed、AgentReviewed、HostProven、HumanAdmitted 对当前资格的派生逻辑；SHALL NOT 用重命名字段或静默兼容恢复同一状态。旧值仅在受控的历史格式与显式版本转换中作为既有事实读取，不授权当前通过。

具有独立采集、登记或按 Capture 提交含义的路径 SHALL 保留，仍验证其真实来源、基础、摘要和授权；采集本身 SHALL NOT 形成 R 通过、Ready 或 Human Accept。仍由原受控 Capture 操作产生的来源事实 SHALL 如实保留，不为清除旧按钮而伪造或删除历史。

#### Scenario: Human 接纳 Preview Capture

- **WHEN** Human 使用仍具独立语义的 Preview Capture 采集或提交路径
- **THEN** 系统 SHALL 保留实际 Capture、Evidence 与 Binding 来源、材料基础及该路径原有授权检查
- **AND** 此路径 SHALL NOT 恢复已删除的独立“确认 Evidence”操作，亦不得自动形成 R 通过或 Ready

#### Scenario: Human 为多个选定 Requirement 接纳一个 Evidence

- **WHEN** 读取历史上 Human 将同一 Evidence 接纳到多个选定 Requirement 的记录
- **THEN** 每个 Binding 的独立接纳来源、适用性与限制 SHALL 保留
- **AND** 系统 SHALL NOT 为未选中的 Requirement 补造接纳，也不继续提供批量确认入口

#### Scenario: Human 接纳不等于接受 Change

- **WHEN** Human 查看历史接纳或执行仍独立的 Capture 操作
- **THEN** 系统 SHALL 保留其实际事实，但不形成 Ready、改变 Stage 或记录 Human Accept

#### Scenario: 读取旧版 Human 接纳

- **WHEN** 读取旧版 Human 接纳且绑定到 Requirement 的 Evidence
- **THEN** 系统 SHALL 保留旧 Evidence、Binding 身份及历史来源
- **AND** SHALL NOT 把旧接纳迁成新正式 R 或 Codebase 结论

### Requirement: 现有 Ready 与 Human Accept 边界保持不变

系统 SHALL 继续仅允许 Core 从精确已密封 Candidate 形成 Ready，并在明确 Human Accept 和受控集成成功后进入 Done。Candidate 的独立 Codebase 复核通过、材料完整性及适用 Gate 条件 SHALL 与 R 证明结论分开；R 未验证或未通过 SHALL 如实进入 Human 可阅读的结果与限制，不充当自动 Ready 否决。待处理交互的数量、类型、呈现或历史 NeedsInput SHALL NOT 阻止 Candidate、Ready 或 Accept，也不被 Ready/Accept 自动清空。

#### Scenario: Candidate 已密封

- **WHEN** 精确 Candidate 满足独立代码复核及其他密封条件
- **THEN** Ready SHALL 仍由 Core 形成，R 各自的实际结论 SHALL 保留
- **AND** 密封、代码通过与 Ready SHALL 均不记录 Human Accept

#### Scenario: Human 仅查看证明

- **WHEN** Human 查看 Evidence、Codebase 结论、R 结论、Gate、Candidate 或 Ready
- **THEN** 系统 SHALL NOT 改变 Stage 或推断 Human Accept

#### Scenario: 托管验收不制造证明
- **WHEN** 有效委托请求接受已成立的精确 Ready
- **THEN** 系统 SHALL 继续保留原 Review、Evidence 和 R 结论及限制，仅由原验收命令结算交付
- **AND** 授权或托管合入来源 SHALL 不被解释为新的证明结果

### Requirement: Requirement 使用当前选中材料综合复核

Core MUST 对本轮权威 ReviewInput 中的每个 Requirement 保存一个综合结论、summary 及完整理由，包括没有绑定材料的 Requirement；应有 R 集合 MUST NOT 从已有 bindings 反推。多个 Evidence MAY 共同证明一个 R；R 整体 reason 与缺口 MUST 保存在 R 层，MUST NOT 复制为每条 Evidence 的否定、理由或新资格门禁。仅显式按当前 R 所属 bindingId 报告的 Evidence feedback MUST 指向该条 Binding，且仅为定点意见。

Requirement、选中集合、相关 Human 意见、Attempt 或精确材料变化 MUST 拒绝旧结论当前适用性；未绑定或其他 basis 观察及 Preview 动态状态变化 MUST NOT 无故使结果失效。已完成且无执行失败的正式复核 SHALL 按其精确语义输入判断当前适用性；App 升级或当前复核规则摘要变化 SHALL NOT 单独使该结果失效。原规则身份 SHALL 保留为评审来源，不重写为当前规则，也不据规则变化推断旧规则存在缺陷。相同有效输入 MUST 复用已完成完整复核，包括正式代码或 R 否定，不能仅因规则升级重新派发直到模型给出通过。系统失败 MUST 与语义否定分开，并使用既有 Ready 请求有限执行和恢复边界。

同一输入存在多份完整历史复核时，Core SHALL 根据既有 Candidate 与受控 Ready 请求来源统一选择正式结果，供代码摘要、R 投影、Ready 复用及精确验收共同消费。Change 当前记录的精确 Candidate 已绑定评审时，SHALL 保持该原 Review 身份及结论；阅读资格 SHALL NOT 混入实际 Action 执行占用等 Accept 执行条件；待处理交互 SHALL NOT 构成 Candidate、Ready 或 Accept 门禁。没有当前 Candidate 来源时，SHALL 按匹配复核所属 Ready 请求的实际受理时间选择最近的完整轮次，不按当前 policy、肯定结论或 SessionId 字典序推断优先级。单份完整历史结果缺少旧请求来源时 SHALL 保持可复用；多份结果的来源缺失、受理时间并列或当前绑定不完整而不能唯一确定时，SHALL 保留既有结构化诊断，不猜测另一份结论、不自动派发新复核，也不改写历史。旧 Candidate 不得遮蔽 Rework 或真实输入变化后的新轮次。

#### Scenario: 同一输入的多份历史复核保持精确来源

- **WHEN** 相同语义输入在旧版本不同规则下留下 A、B 两份完整结果，当前 Ready Candidate 绑定 B，而 SessionId 顺序与实际轮次相反
- **THEN** Core、Host 代码摘要、R 投影与 Accept SHALL 继续消费 B 的同一身份、代码/R 结论、理由及限制
- **AND** 交换 SessionId 的字典序或仅升级当前规则 SHALL NOT 改选 A，原记录与 Candidate SHALL 不被重写

#### Scenario: 未密封材料复用最近有来源的完整复核

- **WHEN** 当前输入没有 Candidate 来源，历史完整复核具有可核对的不同 Ready 请求受理时间，最近轮次正式否定代码或 R
- **THEN** 读取与同输入 Ready 请求 SHALL 复用最近轮次的原否定与来源，不改选较早肯定、不按 policy 选轮次，也不重新派发 reviewer
- **AND** 旧的非当前 Candidate SHALL NOT 覆盖 Rework 后新语义输入的完整结论

#### Scenario: 多份历史复核来源无法唯一确定

- **WHEN** 没有可用的当前 Candidate 精确来源，多份匹配结果的请求来源缺失或受理时间并列，无法唯一确定本次正式结果，或当前 Candidate 的引用失配
- **THEN** Core SHALL 返回既有结构化诊断，Host 保留读取失败或适用性未知；Ready SHALL 不猜测来源或自动新建复核来消除歧义
- **AND** 单份完整历史结果缺少旧请求来源仍可复用；多个当前 Candidate 或破损绑定 SHALL NOT 被静默替换为其他历史 Review

#### Scenario: 无关观察不干扰本轮

- **WHEN** 审查期间增加未绑定观察、其他 basis 材料或 Preview 启停变化
- **THEN** 当前选中语义输入不变，本轮可完成且原始身份可核对

#### Scenario: 相关材料变化拒绝旧结论

- **WHEN** Requirement、选中绑定集合、Human 意见、Attempt 或材料改变
- **THEN** 旧结论 SHALL 保留为历史且不再授权当前 R 或 Candidate，新输入允许新一轮完整复核
- **AND** App 或规则版本单独改变 SHALL NOT 被当作上述材料变化

#### Scenario: 已完成复核跨规则升级继续适用

- **WHEN** App 升级后当前规则摘要与已完成正式复核不同，而其精确语义输入仍匹配
- **THEN** Core SHALL 继续使用该正式代码及 R 结论，并保留原规则身份、结果、缺失的历史 summary 与证明限制
- **AND** SHALL NOT 重写 Review、Candidate 或 Ready 回执，不要求补写摘要、重新复核或 Human 返工作为继续使用的条件

#### Scenario: 规则升级不重审相同输入的正式否定

- **WHEN** 相同语义输入已有完整正式复核，其代码或某个 R 未通过，之后仅 App 或规则版本升级
- **THEN** 查询和相同输入的 Ready 请求 SHALL 继续读取该否定及原理由，SHALL NOT 自动派发新版 reviewer 或把 R 改为未验证
- **AND** 原本缺少完整正式结果或带执行失败的记录 SHALL NOT 因忽略规则差异而获得成功结果资格

#### Scenario: 重复请求与系统失败

- **WHEN** 相同有效输入已有完整复核，或当前请求发生系统复核失败
- **THEN** 系统 MUST 分别复用原结论或返回原系统诊断，不伪造证据否定
- **AND** 系统失败后允许显式恢复重试，不能累计成 Human blocker 或在同一输入上无界重新派发

#### Scenario: 内联观察提交重试

- **WHEN** Agent 使用相同提交意图 requestKey 重试内联观察
- **THEN** Host MUST 在 Change 作用域内复用原回执；相同 key 改变材料、summary 或绑定时拒绝，提交来源仍为首次提交会话

#### Scenario: 无材料的 Requirement 仍有正式结论

- **WHEN** 本轮存在一个没有任何选中 Binding 的 Requirement
- **THEN** 完整报送 MUST 仍包含该 R 的结论、summary 和非空理由；证明不足可正式否定，不得遗漏或默认通过

#### Scenario: 多 Evidence 共同支持一个 Requirement

- **WHEN** 多条观察共同覆盖一个 R，但单条材料各自仅证明部分事实
- **THEN** reviewer MUST 对组合给出一个 R 结论，不要求每条 Evidence 独立覆盖整个 R
- **AND** R 否定 MUST NOT 被复制成所有 Binding 无效；未点名的 Evidence 不获得虚构定点反馈

### Requirement: Agent 语义复核绑定精确输入和规则

Host SHALL 复用现有独立 reviewer，对 worker 请求 Ready 的精确 Change 材料同时完成 Codebase 复核和逐 R 证明复核，并保存来源、输入和规则身份。新建复核轮次 SHALL 使用当时的当前规则；已完成结果的读取、复用、Candidate 密封与 Ready/Accept 消费 SHALL 保留该轮原规则身份，SHALL NOT 要求它等于升级后的当前规则。未完成轮次提交新结果仍 SHALL 满足所属 reviewer 身份、当前报送契约、规则及精确输入的既有接纳条件；本规则不授权接纳跨版本未完成结果或新增跨版本续执行机制。无 R、无 Evidence 或全部 Evidence 已有 Host/Human 可信来源时 SHALL 仍执行独立 Codebase 复核。代码范围 SHALL 限于本 Change 改动及判断所必需的关联上下文，不扩成无边界仓库审计。

worker 与 reviewer SHALL 消费同源冻结承诺、证据核查标准和 Host 环境事实；执行 Agent SHALL NOT 代报、自授通过或改写核查规则。reviewer SHALL 对材料只读，只能通过本轮工具提交自己的正式结果。缺少观察 SHALL 如实进入 R 结论与限制，不被包装成代码 bug；已观察实现缺陷、未实现的冻结承诺与其必要关联影响 SHALL 进入代码审查。额外偏好或未冻结新承诺 SHALL NOT 成为拒绝条件。

#### Scenario: 新轮次与未完成轮次保留接纳边界

- **WHEN** 没有可复用完整结果而新建复核，或升级前尚未完成的轮次提交新结果
- **THEN** 新轮次 SHALL 记录并使用当前规则；新结果提交 SHALL 继续通过所属 reviewer、完整报送、当前规则和精确输入校验
- **AND** 规则不匹配的未完成轮次 SHALL 返回既有结构化失败并保留记录，SHALL NOT 被当作已有成功结果或绕过失败后的显式恢复

#### Scenario: 充分且可读的证明

- **WHEN** 独立复核确认选中观察共同覆盖承诺且说明准确可读
- **THEN** Core SHALL 记录该 R 的正式支持及理由，并保留材料真实来源；是否 Ready 仍由独立代码和其他条件判定

#### Scenario: 不充分或不可读的证明

- **WHEN** 观察遗漏 Scenario、存在矛盾、无依据推断或不可判断的表达
- **THEN** reviewer SHALL 正式给出该 R 未通过及具体缺口，说明当前能力下可行的最小验证方向
- **AND** 普通补证要求 SHALL NOT 自动成为 Human blocker，也不因 R 否定自动否定代码

#### Scenario: 复核输入变化或中断

- **WHEN** 输入变化，或没有已保存正式结果时复核失败、超时、中断
- **THEN** 系统 SHALL NOT 接纳无效结果或复用不适用的旧成功
- **AND** 已保存且适用的完整结果 SHALL 不因随后传输中断被改成语义否定；重试保留精确身份与历史

#### Scenario: 双方使用同一核查依据

- **WHEN** worker 准备证据且 Host 派发 reviewer
- **THEN** 双方 SHALL 使用同源标准、冻结承诺及环境事实；角色权限和职责仍独立
- **AND** 正式复核 SHALL 保存采用的规则与当轮环境，不要求 Agent 自行同步身份

#### Scenario: 补证意见不得扩大承诺

- **WHEN** reviewer 给出补证或代码修改意见、核对 Human 返工意见
- **THEN** 意见 SHALL 指向冻结承诺与实际事实；超范围建议不作为拒绝依据
- **AND** 确知未实现的承诺 SHALL 要求 Rework 或 Human 明确修订 Definition，不能把未实现包装成观察限制后隐式接受

#### Scenario: 没有需求或全部材料可信仍审代码

- **WHEN** 当前 R 集合为空，或所有选中材料具有 Host/Human 可信来源
- **THEN** Host SHALL 仍派发或复用本轮精确输入的独立 Codebase 复核，不使用空集合全称为真或来源可信跳过它
- **AND** 无 R 时完整结果的逐 R 集合 SHALL 为空，不虚构 Requirement 或 Evidence

#### Scenario: 缺少原生观察但没有代码缺陷

- **WHEN** 代码审查未发现应拒绝的实现问题，而原生行为缺少对应真实观察
- **THEN** Codebase MAY 正式通过，相关 R SHALL 正式未通过并说明缺口与限制
- **AND** reviewer SHALL NOT 把缺观察推断为实际 bug；Ready 继续由 Core 的其他条件判断

#### Scenario: 请求者先结束而 reviewer 稍后提交

- **WHEN** Ready 已受理且独立审查仍适用，请求者 Turn 正常结束并完成派发回执，reviewer 随后完成审查
- **THEN** 系统 SHALL 仍允许原 reviewer 通过正式工具提交完整结果
- **AND** 初次 reviewer 派发、结果提交及后续消费 SHALL 采用一致的来源与适用性判断，不以请求者回执已完成分别拒绝

#### Scenario: 原请求停止与普通结束保持区别

- **WHEN** 原请求已被明确停止、所属 Change／Attempt 失效或输入变化，旧 reviewer 回调迟到
- **THEN** 系统 SHALL 拒绝旧执行的提交或消费，保留实际拒绝原因及已保存结果
- **AND** 请求者正常结束的例外 SHALL NOT 恢复已取消请求或授权旧 Turn

### Requirement: Candidate 按可选 Requirement 集合密封

Core SHALL 将 Candidate 绑定当前 Attempt、精确材料、当前适用的完整独立复核及其 R 结论快照。密封 SHALL 要求 worker 的受控 Ready 请求、精确材料上的 Codebase 正式通过、现有 Workspace/Attempt/材料与所选 Evidence 引用完整性，以及当前适用的可选 Candidate Gate 成功。R 集合为空时 SHALL 不要求证明专用 Gate 或虚构 Evidence；R 未验证或未通过本身 SHALL 不阻止 Candidate/Ready。

R 证明不足 SHALL NOT 掩盖实际损坏的材料、跨作用域 Binding 或读取完整性错误；这些仍按所属边界拒绝。旧代码通过、旧 Candidate 或仅有 R 全通过 SHALL NOT 授权新材料。

#### Scenario: 当前 Requirement 均已证明

- **WHEN** 当前 R 均已通过，独立 Codebase 通过且其他密封条件满足
- **THEN** Core SHALL 允许密封精确 Candidate；R 全通过本身不替代 Codebase、材料完整性或适用 Gate 检查

#### Scenario: 当前 Requirement 集合为空

- **WHEN** R 集合为空且 Attempt 精确材料明确
- **THEN** Core SHALL 仍要求独立 Codebase 通过与其他适用条件，然后允许无 Evidence 的 Candidate
- **AND** SHALL NOT 启动或要求证明专用 Service、Preview、截图或 Candidate Gate

#### Scenario: Requirement 或材料变化

- **WHEN** Requirement 或材料在复核、Evidence 接纳或 Gate 成功后变化
- **THEN** 旧复核及 Candidate SHALL 不授权新基础；Change 保持 Running，直到新基础满足独立代码及其他密封条件
- **AND** 旧 R 结论与原始观察 SHALL 保留为历史

#### Scenario: 代码通过且 R 尚有缺口

- **WHEN** 精确 Codebase 已通过且其他密封条件满足，部分 R 未验证或未通过
- **THEN** Core SHALL 允许 Candidate/Ready，并保留实际 R 结论、理由和限制供 Human 判断
- **AND** SHALL NOT 自动把这些 R 改为已通过

#### Scenario: 代码未通过时拒绝密封

- **WHEN** 当前代码正式未通过
- **THEN** Core SHALL 不密封 Candidate；代码否定交还原 worker
- **AND** 待处理交互 SHALL 保留逐条处理入口与权限边界，但其存在本身不构成密封或验收门禁

### Requirement: Host 依权威材料验证并原子保存 Evidence 绑定

系统 SHALL 将每个 Evidence 与 Requirement 的关联表示为独立的 EvidenceBinding，其中包含 Evidence 身份、Requirement 身份、适用性依据、已知限制、来源和材料基础。Evidence 与 Requirement SHALL 支持多对多关系。

没有 Binding 的 Evidence SHALL 保持有效且可检查，但 SHALL NOT 满足任何 Requirement。

系统 SHALL 提供 `submit_evidence(evidence, bindings?)`，用于提交带有可选初始 Binding 的新 Evidence，并提供 `bind_evidence(evidenceId, bindings)`，用于绑定现有 Evidence。系统 SHALL NOT 引入第三种组合式 Evidence 与 Binding 操作。Host SHALL 从当前权威状态派生权威拥有的身份和材料基础。当 `submit_evidence` 包含 Binding 时，Evidence 和所有请求的 Binding SHALL 被原子验证并持久化。与当前 Project、Change、Attempt、Requirement 或材料基础冲突的输入 SHALL 被拒绝，不得静默改写或部分持久化。

Binding SHALL 继续使用 `requirementKey`、`applicabilityRationale` 和 `limitations`，不增加重复摘要、独立结论或 Agent 可填写的系统身份。

#### Scenario: Host 接纳观察结果

- **WHEN** Host 在已绑定的 Running Attempt 中产生或接纳观察结果
- **THEN** 系统 SHALL 从当前权威状态派生所有 Evidence 和 Binding 权威字段
- **AND** 仅当 Binding 的 Evidence、Requirement 和材料基础与当前权威状态匹配时，该 Binding SHALL 被接纳

#### Scenario: 提交的身份与权威状态冲突

- **WHEN** 任何非派生的请求输入无法关联到当前 Project、Change、Attempt、Requirement 或材料基础
- **THEN** Evidence 或 Binding 接纳 SHALL 被拒绝
- **AND** 系统 SHALL NOT 通过静默改写或默认值隐藏冲突

#### Scenario: 一个 Evidence 支持多个 Requirement

- **WHEN** 一个已提交的 Evidence 观察结果关联到多个 Requirement
- **THEN** 系统 SHALL 仅存储一次 Evidence 载荷
- **AND** SHALL 为每个 Requirement 创建不同的 EvidenceBinding
- **AND** 每个 Binding SHALL 保留自身的适用性依据、限制、来源和材料基础

#### Scenario: Evidence 单独提交或稍后绑定

- **WHEN** 调用 `submit_evidence` 时没有提供 Binding
- **THEN** 系统 SHALL 持久化未绑定的 Evidence，且不得虚构 Requirement 关联
- **AND WHEN** `bind_evidence` 随后收到该 Evidence 的有效 Binding
- **THEN** 系统 SHALL 保留 Evidence 身份并仅创建所请求的 Binding

#### Scenario: Evidence 与 Binding 被原子提交

- **WHEN** `submit_evidence` 收到 Evidence 和多个 Binding
- **THEN** 系统 SHALL 在一个事务中持久化 Evidence 和所有 Binding
- **AND** 如果任何请求的 Binding 未通过权威或基础验证，系统 SHALL NOT 持久化该次 Evidence 提交或 Binding 集合中的任何内容

### Requirement: 历史 Evidence 绑定保留原有身份与来源

旧版绑定到 Requirement 的 Evidence SHALL 经已登记的显式版本转换或所属版本化历史读取保留原 Evidence 和 Binding 身份、来源及关联，不得基于 Hash 合并。当前普通读取 SHALL NOT 自动迁移、补默认值或保留旧版写入协议。

#### Scenario: 读取旧版绑定到 Requirement 的 Evidence

- **WHEN** 读取旧版绑定到 Requirement 的 Evidence 记录
- **THEN** 它 SHALL 被投影为一个旧版 Evidence 和一个对应的旧版 Binding
- **AND** 系统 SHALL 保留历史身份和来源，且不得基于 Hash 合并

### Requirement: Agent 回读图片 Evidence 使用原图附件

Agent 的版本化上下文材料 SHALL 以可读元数据描述图片 Evidence，并通过既有图片附件通道提供原图，不把图片编码作为分页正文或摘要。Host SHALL 只提供该 Session 可读范围内、引用与版本匹配的图片；原始 Evidence、真实来源和已保存的正式复核事实 SHALL 保持不变。

#### Scenario: 读取图片材料首段

- **WHEN** Agent 使用当前目录的引用与版本读取图片 Evidence 的首段
- **THEN** 正文 SHALL 包含身份、摘要和来源，原图 SHALL 作为对应图片附件返回
- **AND** 后续正文分页 SHALL 不重复传输图片

#### Scenario: 图片引用过期或不属于会话范围

- **WHEN** Agent 提供旧版本或范围外材料引用
- **THEN** Host SHALL 在返回原图前拒绝读取

### Requirement: Evidence 原件以不可变资源持久保存

Host MUST 将图片原件保存为内容寻址的独立资源，Evidence、命令回执、复核输入与目录 MUST 只持有引用和摘要。资源去重 MUST NOT 合并观察身份、采集时间、目标或绑定用途。旧内联图片 MUST 经显式可恢复升级后使用引用格式；读取 MUST NOT 自动迁移或静默回退。升级失败 MUST 保留原始账本，不得改变历史来源或补造正式结论。

#### Scenario: 相同图片来自不同观察

- **WHEN** 两个 Capture 使用相同图片字节但具有不同采集身份
- **THEN** 原件资源只保存一份，Evidence 与事实保留各自身份，回执和复核不重复编码图片

#### Scenario: 图片升级中断

- **WHEN** 原件持久保存或账本替换失败
- **THEN** 原账本保持可恢复，重新执行显式升级复用已保存资源，不补造新的正式结论

### Requirement: Capture 提交重试保持观察与用途身份

Host MUST 为同一 Capture 和相同绑定用途派生稳定命令身份。重复提交 MUST 返回同一 Evidence 与 binding 回执；不同 Capture 或不同用途 MUST 保持独立。身份由 Host 当前授权范围派生，不由 Agent 重复填写。summary SHALL 参与既有提交内容一致性检查，但不改变同一 Capture 与用途的稳定身份；相同身份携带冲突摘要 SHALL 拒绝，不覆盖旧摘要或另建观察。

#### Scenario: 回执传输不确定后重试

- **WHEN** 任一授权续接会话对同一 Capture 与相同绑定重试提交
- **THEN** Host 返回原始 Evidence 和 bindings，不产生第二次观察记录

#### Scenario: 同一 Capture 重试改变摘要

- **WHEN** 同一 Capture 和相同绑定用途再次提交，但 summary 与已保存提交不同
- **THEN** Host SHALL 返回既有冲突语义，保留原 Evidence、Binding 和 summary
- **AND** 相同摘要的重试 SHALL 返回原回执，不重复登记材料

### Requirement: Agent 按 Capture 引用提交原始证明材料

Agent MUST 能以当前 Attempt 的 Capture ID 提交 Evidence。Host MUST 读取注册的截图原件与窗口状态等采集事实，校验采集时的验证基础及文件摘要，并原子保存为关联的图片和事实材料。Agent 不应搬运图片编码或填写可推导身份。提交 MUST 保存真实 Agent 提交来源与原 Capture 采集来源，由当前适用的独立复核决定 Requirement 结论；不得将 Human 采集冒充 Human 接纳、R 通过或 Human Accept。summary MUST 由提交者提供；同一次 Capture 派生的图片和采集事实材料复用该次观察摘要，不要求 Agent 为 Host 派生对象重复填写。

#### Scenario: 提交当前 Capture 原件

- **WHEN** Agent 引用当前 Attempt、验证基础未变化且文件摘要一致的 Capture
- **THEN** Host 原子保存图片原件和含 Capture ID、图片 Evidence ID、原生窗口状态及采集基础的事实材料，并将两者送入既有独立复核
- **AND** 提交本身不满足 Requirement 或触发 Human Accept

#### Scenario: 拒绝无效 Capture 引用

- **WHEN** Capture 不属于当前 Attempt、缺少采集基础或摘要、基础过期、文件缺失或内容已改变
- **THEN** Host 明确拒绝，不保存部分 Evidence，也不将当前基础追认为采集基础

#### Scenario: 采集期间材料变化

- **WHEN** 采集前后验证基础不同
- **THEN** Host 拒绝发布 Capture，要求在稳定材料上重新采集

#### Scenario: UI 与 Agent 共享 Capture 注册规则

- **WHEN** Human 通过当前受管 Preview 的截图按钮采集材料
- **THEN** Host 保存同样的采集基础及图片摘要，Agent 可按 Capture ID 提交，采集本身不产生 Requirement 通过、Ready 或 Human Accept
- **AND** 若采集期间运行实例已替换，Host 拒绝追加旧截图，不覆盖其他最新 Runtime 状态

#### Scenario: Agent 发现 UI 及先前会话采集材料

- **WHEN** Change-bound Agent 读取材料目录，当前 Attempt 已有注册 Capture
- **THEN** 既有版本化只读目录 SHALL 提供 Capture ID、采集时间、验证基础、摘要、来源 Turn 与窗口事实，不搬运图片编码
- **AND** SHALL 不暴露其他 Change 或 Attempt 的 Capture，不把历史采集追认为当前采集或已接纳 Evidence；实际提交仍执行基础和摘要校验

## ADDED Requirements

### Requirement: Evidence 提交保留由提交者提供的不可变短摘要

新 Evidence 提交 SHALL 包含唯一的 `summary` 短文案与原有 `kind`、`content`；按 Capture 提交 SHALL 包含 `captureId` 与同义 `summary`。`summary` SHALL 为去除首尾空白后 1–160 个 Unicode 字符的单段纯文本，不含换行；它说明主要观察及影响判断的证明边界，不得自行授予 Requirement 通过。Host/Core SHALL 拒绝缺失、空白、超长或类型错误的摘要，不静默截断或从 `content`、`applicabilityRationale`、`limitations` 合成。新当前契约 SHALL 删除自动截取的 `contentSummary` 及其生成/回退路径。

`summary` SHALL 属于 Evidence 的不可变提交内容并进入提交冲突检查；原件 `contentHash` 仍仅证明原始内容完整性。

#### Scenario: 提交可读的短摘要

- **WHEN** Agent 提交内联材料或按 Capture 提交原件，并提供有效 summary
- **THEN** Host/Core SHALL 原子保存摘要、真实原件引用及请求的 Binding，Human 与 Agent SHALL 回读同一份提交摘要
- **AND** 原件摘要 SHALL 继续校验原件字节，summary 不替代原件、适用理由或正式结论

#### Scenario: 摘要不符合提交契约

- **WHEN** 新提交没有 summary，或 summary 为空白、非字符串、含换行或超过 160 个 Unicode 字符
- **THEN** 提交 SHALL 以所属模块的结构化输入错误整体拒绝，不保存部分 Evidence 或 Binding
- **AND** 调用方修正后 SHALL 可沿原提交路径重试；界面和 Host 不从长文生成替代摘要

### Requirement: 独立复核通过受限工具提交正式结果

Host SHALL 仅向已绑定本轮 ReviewInput 的 reviewer 提供既有 sdable_submit_evidence_review，一轮一次完整正式报送同时包含 codebase 的 approved、summary 与非空 reason，以及权威输入每个 R 的 requirementKey、approved、summary、非空 reason 和可选 evidenceFeedback。codebase 与逐 R 的 summary SHALL 与 Evidence summary 使用相同的短文案结构约束，说明各自结论和关键缺口；reason 保留完整分析。evidenceFeedback SHALL 仅包含该 R 当前选中 Binding 的 bindingId 与非空 reason，不包含独立 E 通过或资格字段。approved 的现有布尔表达 SHALL 复用，Host 从是否存在当前适用结论派生 R 第三态。

Project、Change、Attempt、Session/Turn、实际 requester、Ready 请求、材料、Binding 集合及规则身份 SHALL 由 Host 派生，Agent 不得填写或切换。Core SHALL 校验身份、当前适用性、完整性、R 与 Binding 归属，并在所属同一原子边界保存 codebase 与全部逐 R 结论、summary 及理由、反馈；缺项不得默认 pass，也不得产生半份结果。每轮仅有一份正式结果，相同语义内容重试返回原记录，冲突报送拒绝。

正式结果 SHALL 以持久 Review 为准，不从正文、最终 JSON、Provider 完成或工具成功猜测。旧结果生成协议及解析回退 SHALL 不可达；历史读取仅保留原事实。系统错误不构成语义否定。工具 SHALL 不授予修改材料、Binding、Stage 或 Human Accept 的权限。

#### Scenario: 过程说明不污染正式结果

- **WHEN** reviewer 产生过程文字，再以工具完整报送，随后输出总结
- **THEN** Host SHALL 使用已持久完整结果，聊天仅供阅读而不参与解析

#### Scenario: 无效结论不产生部分接纳

- **WHEN** codebase 缺失，R 缺失、重复、伪造，summary 不符合契约、理由为空、字段非法，或反馈 Binding 不属于该 R 的选中集合
- **THEN** Host SHALL 结构化拒绝，原复核、材料与资格事实完整保留
- **AND** 仍有效的本轮 MAY 纠正后完整提交，非法调用不变成证据不足结论

#### Scenario: 越权会话无法报送评估

- **WHEN** worker、其他 reviewer、普通子任务或未绑定调用方尝试报送
- **THEN** Host SHALL 在写入前拒绝，不能通过目标参数切换作用域

#### Scenario: 同一结果重试与冲突提交

- **WHEN** 已保存后重试相同语义内容或改报不同内容
- **THEN** 相同内容 SHALL 返回原记录；数组顺序不制造重复，冲突内容拒绝且保留原记录

#### Scenario: 结果保存后回执丢失或连接中断

- **WHEN** 完整结果已持久，但工具回执丢失或随后 Provider/Turn 异常
- **THEN** Host SHALL 回读同一完整结果并保留结论；后续诊断不能覆盖它
- **AND** 输入后来变化时仍保留历史，并阻止当前使用

#### Scenario: 没有正式结果的正常结束

- **WHEN** reviewer 未成功完整上报就结束，即使聊天含合法 JSON
- **THEN** Host SHALL 记录交付失败，不提取正文或伪造 codebase/R 拒绝

#### Scenario: 结果保存失败后恢复

- **WHEN** 同一原子保存失败后在仍有效本轮重试
- **THEN** 首次失败 SHALL 不留下 codebase、逐 R 或反馈的部分提交；重试可保存一次完整结果
- **AND** 保留主错误与既有 handling_failed 诊断

#### Scenario: 结果通道不受支持

- **WHEN** Provider 无法提供所需受限工具通道
- **THEN** Host SHALL 明确能力或派发失败，不降级为聊天 JSON、其他 Provider 代报或 worker 自报

#### Scenario: 历史记录保持既有事实

- **WHEN** 读取或升级没有 Codebase 字段的历史 Review
- **THEN** 系统 SHALL 保留旧来源、输入、逐 Binding 结论和历史接纳；Codebase 缺失保持无正式结论
- **AND** SHALL NOT 从旧 R、聊天或当前环境默认出代码通过，也不得用旧格式自动授权新 Ready

#### Scenario: 完整提交覆盖零需求与无材料需求

- **WHEN** 权威输入为零 R，或包含没有 Binding 的 R
- **THEN** 前者 SHALL 接受非空代码结论加空逐 R 集合；后者 SHALL 要求每条 R 结论，缺材料也不能省略
- **AND** codebase 与逐 R 部分分开提交 SHALL 被拒绝

### Requirement: 当前证据集合由已有适用性与关联决定

Core/Host SHALL 使用同一当前 Attempt、材料基础、Requirement 身份与选中 Binding 规则生成 ReviewInput 和当前 R 材料投影。失效关联 SHALL 自动退出当前集合，不要求 Human 解绑，不新增 active 标记、淘汰状态或独立选择规则。提交较早、后来新增 Evidence 或正式结论未通过 SHALL NOT 单独使仍适用材料失效。一个 R 可由多份材料共同证明，同一 Evidence 的其他有效 Binding SHALL 保留。

当前 Attempt 中没有任何 Requirement Binding 的 Evidence SHALL 属于 Change 级未关联材料；曾绑定但当前失效的 Evidence SHALL NOT 因过滤掉旧 Binding 而被重新归为未关联。历史 Review、Accept 依据和记录 SHALL 保留当时的关联与必要原件。退出当前展示 SHALL NOT 触发物理删除。若所属存储已有获授权清理，只有同时不存在当前用途及需保留的 Review、Accept、历史、回执或其他 Requirement 引用时才 MAY 删除对应记录或原件；不能只查当前 R。本条不新增定时清理器、人工解绑入口或历史保留期限。

#### Scenario: 旧基础关联退出当前需求

- **WHEN** Binding 的 Attempt、材料基础或 Requirement 身份不再符合当前复核输入
- **THEN** 当前 R SHALL 不再列出该材料，也不显示旧材料数量或专用历史材料入口
- **AND** 已保存历史仍 SHALL 保留当时关联及必要原件，当前投影和 ReviewInput 对适用性一致

#### Scenario: 未关联材料属于 Change

- **WHEN** 当前 Attempt 存在从未绑定任何 Requirement 的 Evidence
- **THEN** SHALL 仅在 R 切换区域之外提供 Change 级未关联材料入口；无此类材料时不显示入口
- **AND** 过滤失效 Binding SHALL NOT 把旧材料送入该入口，未关联材料不改变 R 结论

#### Scenario: 多材料和跨需求关联继续有效

- **WHEN** 较早 Evidence 仍适用于当前 R，或同一 Evidence 在另一个 R 仍有有效 Binding
- **THEN** SHALL 保留全部有效用途，不因后来提交或一个关联失效而删除其他有效关联
- **AND** 当前被正式判为不足的材料 SHALL 继续可读，其关键缺口不得因隐藏历史而消失

#### Scenario: 历史与回执引用阻止物理删除

- **WHEN** 材料已无当前适用关联，但已保存 Review、Accept、历史、回执或其他 Requirement 仍需引用它
- **THEN** SHALL 保留必要记录及原件；退出当前集合不改写历史关联、原件摘要或正式结果
- **AND** 只有所属 owner 证明不存在当前用途及全部受保护引用时，获授权的既有清理才 MAY 回收；无法确认时不删除
