# Codex 原生审批接入方案

状态：Proposed，待评审；基于 2026-10-03 的仓库和 staged codex-acp 1.12.0 源码。未以本方案验证正在运行的 App、真实主／子 Agent 或 Human Accept。

## 1. 目标与决定

主 Session 和任意受管子 Session 的权限请求，都应有真实来源、完整内容、可发现的 Human 入口和可验证的响应结果。审批的含义、执行范围与拒绝规则由原生 Provider 决定；SDable 保有自身已存在的治理权威，并完成 Host 接入。

采用现有 ACP v1、SessionController、受管父子 Session、Human 回答事实和投影机制。Codex app-server 作为语义参照，不新增直连执行路径。不把原生 subagents 引入本轮。

本轮模型不向 Agent 增加参数：父 Session、Turn、Project、来源请求、默认权限与展示位置均由 Host 从现有事实推导。

## 2. 问题归集与因果边界

| 编号 | 现象、触发与证据 | 最早可控制的原因与 owner |
| --- | --- | --- |
| P1 | staged 1.12.0 中 requestApproval 与 approveForMe 都进入 agent；connector 每轮显式发送 agentMode.approvalsReviewer，覆盖启动环境意图 | providers/codex.rs 的模式映射。已确认源码差异，运行中 App 版本仍须核验 |
| P2 | 主／子审批只剩标题；不同 allow_once 选项被压成第一个，额外权限的 Turn 范围被显示为一次操作 | acp_transport.rs → AgentPermissionRequest → InteractionPayload::Permission → bool 的共同协议边界 |
| P3 | 用户在其他根会话、子详情或 Project 时看不到待处理审批；Host 可持续等待 | 活请求没有完整投影到应用外壳和父行，AgentInteraction 只轮询当前 family |
| P4 | 自动拒绝没有已验证的精确重试入口 | 原生能力到 connector 的接入边界；不是“所有拒绝都必须自动转人工”的规则缺失 |
| P5 | ACP stdout reader 调用 permission handler 后同步进入 request_interaction 等待；其后才继续读取通知和关闭 | acp_transport.rs 把协议读取与 Human 等待串行化。源码链路已确认；具体 EOF/取消表现须用协议 fixture 复现 |
| P6 | InteractionPayload 历史仍按当前标题/action 类型解码；取消也被 bool 合并为拒绝 | 生产响应类型与持久历史解释过度合并。取消、明确拒绝、回答已记录但交付失败必须区分 |

P2 与 P6 属于同一请求／决定合约，统一改造；P3 消费该合约；P5 在 transport owner 内解决，不通过 UI 超时掩盖。P4 先核验实际能力，不发明通用拒绝转人工机制。

另有已知的 Reviewer 原生只读隔离问题，直接引用 [既有诊断](../align-evidence-review-contract/design.md#实施核查与剩余阻塞)：拒绝额外权限不等于阻止 Provider 在原 sandbox 内写入。本方案只保留角色的额外权限拒绝，不能据此宣称 Reviewer 材料只读已经成立，也不重新调查或顺带修复该问题。

## 3. 成熟方案与采用范围

| 来源 | 已成立的机制 | 本方案采用范围与限制 |
| --- | --- | --- |
| Codex app-server | 原生请求携带执行身份、操作详情、可选决定；权限可区分 Turn/Session，存在请求结束通知 | 作为语义基准；不能把 app-server 字段或通知假定为 ACP 已转发 |
| Codex subagents | 子任务继承父权限；交互客户端可呈现后台线程审批；无新审批通道时失败返回 | 复用继承和 Human 交互语义，SDable 仍持有受管子 Session |
| Codex Auto-review | 显式拒绝有理由；精确重试仍受审核；超时与拒绝不同 | 不复制 reviewer、熔断器或内部批准标记；只接入暴露且验证过的原生入口 |
| ACP v1 | request_permission 携带 toolCall 与 options；回应选定 optionId 或 cancelled | 作为实际传输合约。option kind 是提示，不足以代替选项的实际含义；不接纳 v2/RFD 草案能力 |

官方来源：[Codex approvals](https://learn.chatgpt.com/docs/app-server#approvals)、[Subagents](https://learn.chatgpt.com/docs/agent-configuration/subagents#approvals-and-sandbox-controls)、[Auto-review](https://learn.chatgpt.com/docs/sandboxing/auto-review#denials-and-failure-behavior)、[ACP v1 permissions](https://agentclientprotocol.com/protocol/v1/tool-calls#requesting-permission)、[ACP v1 Turn cancellation](https://agentclientprotocol.com/protocol/v1/prompt-turn)。

## 4. 权威与能力矩阵

| 事实 | 权威 | SDable 的职责 |
| --- | --- | --- |
| sandbox、approval policy、reviewer、原生 grant 生命周期、执行结果 | Provider/runtime | 配置、协商和忠实投影；不另做审核 |
| 当前活请求、请求与连接/Session/Turn 的绑定、回答路由 | Host 的既有交互 owner | 唯一登记、取消、回传与注意力投影 |
| Human 实际选择 | Human；Core 保存已接纳事实 | 先持久化再交付，准确展示已记录／交付失败边界 |
| 父子 ownership、角色、工作区绑定、治理工具准入、Definition/Ready/Accept | 既有 SDable Core/Host 领域 | 原生批准不能改写这些事实 |

审批不是额外的一次 Change Accept。fullAccess 也不赋予 Agent 提交本应由 Human 作出的治理决定的能力。

当前可规划的能力：

- ACP 选项透传、取消、操作详情、模式协商、后台可见性：本轮必做。
- codex-acp 已提供的 Turn、Turn+strict auto review、Session 权限选项：原样保留，必须逐一回传其 optionId。
- app-server 的任意权限子集编辑：当前 ACP 离散选项未证明支持，不显示自定义路径勾选或自造子集响应。
- denied-action 精确重试、单请求原生 resolved 通知：必须查明 connector 暴露情况。不能把 TUI /approve 或原生 app-server 文档当作 ACP 可调用 API。
- 主／子角色以外的 Provider 能力：共享 ACP 合约接受迁移，原生模式值仍由各自 Provider Profile 负责，不套用 Codex 专属选项。

## 5. 权限模式与角色

针对已核验的 staged codex-acp 1.12.0：

| SDable 意图 | native mode ID | reviewer / approval policy | sandbox |
| --- | --- | --- | --- |
| 请求批准 | read-only | user / on-request | workspace-write |
| 帮我批准 | agent | auto_review / on-request | workspace-write |
| 全权访问 | agent-full-access | user / never | danger-full-access |

read-only 是该 connector 的历史 ID，不表示文件系统只读。模式映射归属于已验证的 Provider 适配，不能让 UI 根据 ID 名字推断 sandbox，也不能仅设置 CODEX_CONFIG 后假定每轮生效。

新建、恢复及下一 Turn 都须使用实际声明并确认的模式。缺失、拒绝或降级在 prompt 前失败；保留原选择，不切换 Provider 或 fullAccess。证据同时检查协商响应和 connector 实际发出的 Turn 配置，运行时不新增源码字节门禁。

普通受管子任务从已接纳父源 Turn 继承权限，随后按自身角色与实际能力准入。后续 Composer 选择不会改变已有子 Turn；某个子 Session 的原生 Session grant 不授予父或兄弟。原生 Session grant 的撤销／保留服从 Provider，不承诺改变下拉框就撤销所有旧 grant。

fullAccess 的行为变更须显式评审：它配置原生全权模式，Host 不再因此无条件允许所有残余 Human 请求。原生仍请求决定的操作按实际请求呈现。Questions/Form/Url 的 accept 也不成为通用权限批准。

已通过精确 SDable MCP 工具准入的调用继续走原责任模块；该例外只消除同一已准入调用的重复包络，不按工具标题或厂商名普遍放行，不获得 Definition 或 Accept。

原生外部路径/网络批准仅改变该原生环境被允许的访问。它不把外部目录变成 SDable 托管材料、不扩大 Project 账号或领域能力。实施时以 delta 替换旧 Spec 中将这些层次混写的禁止语句，不能保留互相矛盾的承诺。

## 6. 最小请求与响应合约

继续使用 InteractionRequest，不创建 Approval 实体。Permission 分支扩展为：

| 内容 | 生产者／用途 |
| --- | --- |
| 现有 requestId、Session、Turn | Host 绑定；UI 仅回传既有 ID |
| toolCallId、title、kind、content、locations、rawInput、rawOutput 中实际收到的操作资料 | ACP 原始来源；展示与回答审计。省略字段可由同一 toolCall 的既有投影补齐，不能跨请求猜配 |
| options 中的 optionId、name、kind | 原生可选动作；完整保留顺序和身份，不归并同 kind 的不同项 |
| 已验证的 Provider 元数据 | 在所属 Provider parser 只分类一次，例如 cwd、reason、环境和明确权限范围；通用层不猜私有字段 |

UI 消费可审阅的摘要和原始详情。命令、目录、文件差异、网络目标各按真实内容显示，缺失则标明未提供。未知 kind 可用通用安全展示；原生 optionId 和标签保持可选择且经过校验。非法协议结构、重复 optionId、已知扩展的无效结构则拒绝该请求并报告协议错误，不能猜一个允许选项。

权限响应采用 ACP 的 selected(optionId) 或 cancelled。保留 Provider 选项的真实 label；只有明确已知语义可以本地化，不能把所有 allow_once 显示为单条命令。允许范围不由按钮颜色或 option kind 推导。

响应验证由原请求快照决定：
1. 身份仍属于原连接、原 Session、原 Turn，且请求仍有效；
2. optionId 确实属于该请求，不能回答其他请求的选项；
3. 决定仍符合既有角色/领域准入；
4. 记录 Human 明确选择后再交给 Provider。无默认选项，无倒计时自动同意。

拒绝使用原生拒绝选项；取消使用 cancelled。cancelled 表示撤销该交互，不承诺 Provider 因此结束整个 Turn；用户要停止任务仍使用既有 Stop。系统取消不伪装为 Human 拒绝。

## 7. 处理流程、并发与恢复

流程：Provider 原生请求 → ACP 无损解析 → Host 绑定并登记活请求 → 投影注意力 → Human 选择 → 校验与持久化 → 原连接回包 → 原生执行结果。

ACP reader 只分发，不能等待 Human、持有 stdin 锁等待或阻止 EOF。在现有交互 owner 内分开“登记”和“等待/完成”：ACP 走可取消回包，已有同步 MCP 问答在自己的 worker 等待同一个 owner。transport 仅保存回包相关性，不另建可竞争的审批状态。

同一 Turn 可有多个独立 Permission 请求；现有 requestId/接纳顺序负责稳定展示。Questions/Form/Url 的原有准入规则不扩大；将通用问答的“一个待回答请求”明确限定为该问答工具，不借此丢掉原生并发审批。根与各子请求统一按接纳顺序呈现，其他运行继续，不由父 Agent 排队或转述。

| 情况 | 处理 |
| --- | --- |
| 导航离开、折叠、UI 重载 | 请求保留；重读 Host 快照，未回答不生成任何决定 |
| 接纳回答前存储失败 | 不发送原生允许；保留有效请求和已输入选择，可明确重试 |
| 同一回答重复提交 | 复用原持久身份；最多一次交付，重复命令不能再次执行原操作；不同决定冲突拒绝 |
| 回答已落库但回包写入失败 | 保留回答及结构化交付错误，不能宣称 Provider 已批准或操作成功 |
| 写入成功但随后断连，执行结果未知 | 保留未知结果，不自动重发决定、命令或 prompt |
| Stop、源 Turn 结束、Provider 明确清理原请求 | 清退对应请求；连接可写时按协议取消，迟到回答拒绝 |
| 连接 EOF、进程退出或明确无可用审批通道 | 从 owner 失败收束，移除可操作投影并把错误送回原执行/父流程，不能永久保持待批准 |
| Host 重启 | 只恢复历史和已存治理事实；旧活请求不复活、不自动回答或恢复 Turn |
| 用户长时间未回答，但连接和 Turn 均有效 | 允许继续等待，不引入通用审批 TTL；待审批可见，Stop 始终可用 |

窗口隐藏、切页或 UI 暂时未挂载不等于失去审批通道；只有原执行/连接已结束，或运行方式明确无法提供 Human 交互时，才按不可用收束。

ACP v1 没有天然等同于 app-server 的 serverRequest/resolved。标准路径依靠原请求回应、Turn/连接生命周期收束；若 connector 需要传出单请求失效，先验证其实际扩展。无法证明仍有效的旧请求不能转交到重连后的新连接。

不承诺跨进程“恰好执行一次”。本地回答幂等、一次交付与 Provider 实际执行结果分开陈述。所有失败沿既有结构化错误封装传递；保留主错误，用 handling_failed 追加收尾失败，不在 UI 重分类字符串。

## 8. 后台呈现

- Projects 的所属项目行显示由活请求派生的“待批准 N”；N 只计该项目的有效 Permission 请求。
- 项目内父行显示待批准标记与数量；来源详情包含真实子 Session、操作和范围。子行和只读子详情保留只读导航，不获得审批控制权。
- 沿既有 Project 与父 Session 导航到所属交互面板；不因新请求自动换页、打开弹窗、抢焦点或重排用户工作现场。
- 请求变化通过现有投影失效通知刷新；首次加载、窗口重新激活后读取同一 Host 快照，并共享缓存/in-flight。组件不各建待审批队列。
- 全局摘要只读活运行时登记的 Project/根/源请求身份与必要标题，不扫描全部 Project Store、不重连历史 Provider。点击后才按既有 Project-opening 路径进入对应材料。
- 提示是请求投影，不持久化为另一个 Session 状态，不把 running 改造成新的审批生命周期。已有父整体 Stop 与子占用规则保持。
- 基础交付不增加系统通知、声音、提醒定时器或独立审批中心页面。

## 9. 自动审核拒绝与精确重试

复用现有 ApprovalReview activity 的结构化来源，区分 denied、timedOut、aborted 与执行失败，展示原生理由及对应操作。普通 Permission denied 不自动创建可批准请求。

本轮先在实际连接上检查 native denied-action retry 是否被暴露：
- 若已有稳定或明确协商的原生入口：把一个真实拒绝身份与 Human 明确决定传回原会话，让原生控制精确匹配、次数、上下文与再次审核；只显示该连接实际支持的按钮。
- 若 ACP 未暴露而原生有可用入口：仅在 connector 原边界补充经过协商的薄透传；不得引入第二 Codex 连接、另开 Session 或复制自动审核内核。
- 若连原生可调用入口也未证明：显示原因和能力不可用，正常对话允许 Agent 汇报、选择更安全方案或停止。不开工制造“批准后重试”按钮，不从普通用户消息合成 developer 批准标记。

目前仅确认 TUI 文档与 staged connector 的审批桥，未证明后一能力已接通。必要闭环可以在“该能力不可用且正确解释”下验收；不能宣称与 Codex TUI 功能完全等价。

## 10. 持久历史与升级

继续使用 InteractionResponseFact 保存已接纳 Human 回答。精确 Permission 请求和选中 optionId 进入已有 request/response 字段，不新增独立批准账本、完整原始协议日志或活请求持久化。

当前 Sessions owner 数据版本为 17。本次 payload 语义改变须按实施时真实最新版本登记相邻升级，当前计划为 17→18；若其他已授权工作先占用 18，则顺延，不重编号已有迁移。

旧 Permission 的 title + accept/decline/cancel 只证明旧系统接纳过该回答，不能推出真实 optionId、单次或 Turn 范围。转换须：

- 用冻结的来源结构及验证器精确识别；
- 保留原 request/response JSON、身份、序列、显示锚点和原历史文本，转入只读历史表示；
- 缺失选项和范围明确未知；旧记录不能进入新请求执行或回包路径；
- 不用当前类型补默认值，不把 accept 迁移为新原生 allow_once；
- 如既有 LegacyRendered 无法保留原 JSON，则在现有历史值类型增加专用历史分支；它只供回读，不构成第二套活审批协议。

升级复用 StorageUpgradePackage、Host 停写/备份/副本转换/原子发布。相邻单测验证真实 v17 来源、保留业务不变量、失败无部分提交、重启续行、二次启动及回读；不修改历史审计摘要。代码回滚不能让旧二进制直接读新格式，恢复使用既有受控备份流程。

Agent 历史回放仅供观察；即使带出旧工具或权限信息也不创建活请求、不再次回答。新的 Human 回答事实不依赖 Agent 普通正文可恢复。

## 11. 复用与文件职责

| 责任与候选 | 施工边界 |
| --- | --- |
| providers/codex.rs、permission.rs、AgentPermissionMode | 修正模式及原生残余请求语义；其他 Provider 保留自己的模式映射 |
| agents/catalog.rs 的请求类型、capabilities/mod.rs、interaction.rs | 扩展原 Permission 分支与响应验证；共用现有交互 owner |
| acp_transport.rs、acp_process.rs | 将权限解析、相关性和取消回包收敛到 ACP 权限模块，reader 保持分发；进程生命周期仍归 AcpProcess |
| commands/agent_interaction.rs、subagent_communication.rs | 原请求命令路由、摘要与 wait 投影；不让父消息授予权限 |
| InteractionResponseFact、Session SQLite、storage_compatibility | 精确回答、历史转换和所属版本；不存活回调 |
| AgentInteraction、ElicitationPanel、ProjectSessionRail、ProjectLibrary | 专用 Permission 呈现复用交互框架；问答和表单语义保持 |
| control_plane/projection_events、现有前端事件/读取机制 | 为请求变化扩展投影失效与活摘要；不恢复全局历史读取 |

基线 acp_transport.rs 769 行、session_controller.rs 775 行、ProjectEntry.tsx 845 行。实施不得把新协议和注意力逻辑继续堆进这些文件。若达到 900 物理行，先做职责拆分检查；行为文件不得超过 1000 行，拆分后各文件目标不超过 800 非空行。

建议 ACP 权限模块负责 wire request/response、相关性和完成；Host interaction 模块负责有效请求与 Human 回答；UI PermissionPanel 负责操作和选项呈现。三者不是平行审批实现，其生产者、消费者和失败 owner 各有明确边界。

## 12. 实施顺序与退出条件

| 批次 | 内容 | 退出条件 |
| --- | --- | --- |
| A：能力与合约定稿 | 核验真实 connector/版本及模式，确认 retry/单请求清理能力；合成同名 Spec，确定历史格式 | 能力矩阵有依据，未支持明确不可用，不改外部安装来伪造支持 |
| B：类型、历史与升级 | 同批删除 bool/通用 action 权限链，定义原生选项合约，迁移历史并适配全部生产调用方 | 编译、相邻迁移、请求/响应契约测试通过；不发布新旧协议双轨中间态 |
| C：transport 与 Host | 非阻塞 reader、多请求、原身份回包、取消/EOF、精确回答与角色准入 | 协议 fixture 与 Host 成功、拒绝、取消、失败/恢复测试通过 |
| D：呈现与后台可发现性 | Permission 面板、应用摘要、父行标记、导航与共享读取 | 浏览器实际组件证明内容/范围/来源完整，切页和重载无幽灵请求 |
| E：原生验证与收口 | 临时材料上的安装 App、真实 Codex 主/子验证；有原生 retry 才验该分支 | 证据绑定材料/二进制/connector/场景；审查范围后才申请 Current 推广 |

批次以依赖顺序执行，不创建平行控制面。共同类型、存储升级和同名 Spec 由一个 owner 收敛。独立组件开发也须在上述合约确定后进行。方案阶段不分派 Agent；后续用户已明确授权由主 Agent 协调、独立工作树及分工施工。共享协议由主 Agent 收敛，存储、ACP 与 UI 分别拥有有限文件范围。

完整验收矩阵见 [coverage.md](coverage.md)。任何未经真实 Agent 验证的能力保留未验证；页面正常、测试 fixture、commit 或构建成功均不能替代原生证据。

## 13. 本轮交付及实施边界

方案提交 59be6c4aa 保留为设计基线。后续授权实施位于 codex/approval-boundary，实际完成项、未验证范围及执行结果见 verification.md 和 tasks.md。Sessions 17→18 与 Project 5→6 由所属 owner 原子转换；Current 和其 Catalog 场景基线保持未推广。

已按后续用户授权开始实施。原生 retry 能力未由当前 connector 暴露，按本方案能力边界保留不可用并如实标明差距；若要更换协议、fork 内核或处理 Reviewer 原生隔离，须另列范围并由用户决定。
