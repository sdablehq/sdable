## Context

基线为 0a07386f6031f954e166955afcdf224be39fd102 的独立干净 worktree。本次为外部工具执行的 manual-governed 开发，不推断 Definition 确认、Ready、Human Accept、合并或发布。

## 问题归集与责任

| 现象 / 触发 | 证据与原因 | 责任边界 |
| --- | --- | --- |
| 同 Change 换 worker 后复核无法正确分组 | ready_request::handle 在接纳时有 session，ReadyRequest 与 async closure 未保留；ensure_implementation_receipt 复用旧 execution | Ready 请求接纳和 review 创建 |
| 用 parentSessionId 会引入控制语义 | Session delegation 和停止均消费该字段 | 来源链保持独立，只由 Host 投影 |
| reviewer 落库后 begin_review 失败留下半成品 | 两个持久化调用分开，运行只读判断读取 review_for_session | 复用 Project 同事务 Session/Work 提交 |
| Stop 后仍可能开始已创建的 reviewer Turn | 创建接纳与 Turn 登记分离，Stop 可在中间完成；Stage 仍为 Running | Turn 登记持有原 execution_registry 停止锁时重新校验当前 Active 与 Attempt |
| 默认选择可能把复核当普通讨论 | Session 选择和 Rail 当前仅识别委派关系 | 所有相关导航入口使用同一展示分类 |

## 来源与最小模型

ReadyRequest 新增 requesterSessionId: SessionId | null。新接纳必须来自 Host 实际调用 Session；null 仅表示历史未知。EvidenceReview 新增 readyRequestId: string | null，引用同 execution 中已接纳请求。只保存单向来源链，不冗余保存 worker 或 children。已接纳请求和 reviewer 不改绑；查询、重试和接续同 Change 不改变来源。

异步工作携带已持久 ReadyRequest，review_command 由 requestId 派生，避免以当前活跃会话和执行旧 owner 认领。相同请求创建同一 reviewer；同身份不同输入拒绝。复用既有事务将 Session 和 EvidenceReview 一起提交，成功后 adopt_committed，再按原路径派发 Turn。创建/提交失败不得留下半个新来源链。

## 成熟方案比较

OpenTelemetry 的 [links](https://github.com/open-telemetry/opentelemetry-specification/blob/main/specification/overview.md) 将异步因果来源与 parent/child 区分。这里只借鉴关系语义；没有追踪数据或跨系统 tracing 消费者，不引入 tracing SDK、通用 Session 图或调度器。具体实现直接复用仓库 Ready 回执、Session/Work 事务和 projection。

## 存储

生产 Work payload 由统一 Project layout 拥有，新增 3→4 相邻转换，Session schema 17 不变。旧 Ready/Review 的准确历史形状通过既有来源校验后，显式加入 null。历史不能从 ActionExecution.sessionId 证明本轮请求者。保留旧版本执行器的实际目标、历史身份和审计字段，不重写 checksum。

转换复用 Host 升级 package、备份、writer lease、事务与重新读取验证；只读正常打开不隐式补字段。测试覆盖真实旧格式、payload 保留、失败无部分提交、重试、二次打开与多步链。旧产品原始业务数据和真实安装升级不由 fixture 证明。

## Host 投影

只读取 review/request 的轻量导航元数据，不把 Evidence 正文及完整审查输入加载到 Rail。验证 Project、Change、execution 与实际 Session 范围，反向派生 requesterSessionId。轮次由该 worker 的请求接纳顺序（createdAtMs、requestId、reviewer ID）稳定派生；时间只排序，不建立归属。

SessionProjection.evidenceReview 包含 requesterSessionId、order、status。status 来自已有 verdict/failure；pending 表示尚未结清，不代表运行，活动继续来自真实 Turn。没有可证明来源的历史保持 null 并可只读访问，不合并到当前 worker。投影不新增持久状态。

## UI 与权限

复用现有 children 展开状态与每批十项。关联 review 与真实委派子项同层，不在顶层重复出现；当前 worker 首次出现子项可自动展开一次，之后尊重手动折叠。新日志/状态不抢焦点、不改变 worker 排序。标题使用证明复核与轮次，不从标题或正文推断结果。

点击 review 复用主区域只读详情；worker 保持挂载，草稿、附件与滚动可恢复。普通会话默认选择排除 reviewer；未知历史 reviewer 顶层入口仍打开只读详情。委派的 delegatedParentSessionId、消息、停止、配额、审批和自动续轮集合继续只消费 parentSessionId；review 来源关联不参与这些能力。

普通委派子 Session 当前继承 Change 且获得 Ready submit，可能在局部子任务完成时提前触发整项复核。经用户明确授权，目录仅向子任务提供 status，Ready 入口在写入前复用同一资格规则拒绝 submit。根工作会话汇总后提交。历史子来源和已归档/不可见来源仍保留真实身份，并以顶层只读入口访问；不创建第二层、不把来源改成父会话。本次不扩展至其他工具权限。

## 文件所有权与批次

1. 主协调写本 Change 的 delta、design、coverage 和任务记录。
2. 后端 Agent 拥有 ReadyRequest、EvidenceReview、接纳/创建链及 project layout 转换和邻近测试。新的 reviewer 事务放入 AuthorityRepository 邻近独立责任模块。
3. 前端 Agent 拥有 src types/model/rail/detail/导航及相关 browser fixtures/tests。
4. 主协调拥有 Host projection、轻量 SQL reader、projection 测试，统一接口并集成。共享 mod/export 由 owner 协调，不并发改同一规则。
5. 验证后 staged diff 复核，单个明确 commit；不合并或发布。

ProjectEntry 当前 834 行，修改若达到 900 行先按职责拆分，不能压缩排版。其他当前拟改行为文件未触及门限。

## 验证与限制

最小必要 Scenario 测试覆盖：同 Change 两个 worker、异步传递、重复回执、多轮、创建失败与重试、刷新/重开、旧来源未知、稳定顺序、折叠、分页、只读返回草稿附件滚动，以及委派权限保持。

执行 OpenSpec strict、Scenario coverage、受影响 Core/Host 测试、TypeScript 与浏览器用例；需要完整套件/构建时走 Catalog。原生 App、真实 Agent、旧发布物升级及 Human 验收分别记录。本次按用户追加授权替换 reviewer 结果传输，删除对 Assistant 回复 JSON 的解析；不修通用 Transcript 的 commentary/final 合并或增加结果 Modal。

## 能力注入与复核上报

用户明确授权将本次触及的身份能力组合收敛到 Host 声明模块。组合从已有 AgentTrigger、parentSessionId 与持久 review 推导，不新增可写 role 字段。声明覆盖普通工作工具、根会话委派、子到父通信、Ready submit/status 和 reviewer 结论提交；既有 Stage、Subject、域内权限不被这一组合替代。装配与直接调用准入读取同一声明，通用业务 handler 保持所属模块。

MCP 的 [工具规范](https://github.com/modelcontextprotocol/modelcontextprotocol/blob/main/docs/specification/2026-07-28/server/tools.mdx) 已提供结构化输入、明确工具结果和服务端输入/访问校验。本项复用现有 MCP/ToolGateway 与动态工具机制，不增加协议、策略引擎或配置 DSL。专用工具名字为 sdable_submit_evidence_review，参数只有 verdicts；身份、原始输入和当前验证基础由 Host 绑定。

先删除旧 Transcript JSON 解析入口，再接通工具生产者和持久结果消费者。上报复用现有 EvidenceReview.verdicts 与 admission 事务，成功后返回回执；同结果幂等，冲突拒绝。没有上报即无复核结论；已接纳上报在后续 Turn 断流时仍保留。Ready 消费时重新校验当前输入，不能因工具成功越过 Candidate/Ready 谓词。该结果通道改动不新增持久 payload 字段；layout 3→4 仍只负责来源链字段。

后端 Agent 拥有 Core 幂等结论、专用上报 handler、原解析入口替换、POLICY、工具身份和生成类型；主协调拥有 session_capabilities 声明、agent_turn_tools/execution 和 Ready 资格接线；前端 Agent 拥有新增工具中英文标题。验证覆盖真实 handler/schema/错误投影和 Provider 工具路径；真实安装与真实 Agent 尚未取得时明确留作未验证，不能用 fixture 替代。

Spec 收口采用新增 Requirements，并完整修改 Current 的「Agent 语义复核绑定精确输入和规则」Requirement，保留三个原有 Scenario，明确接纳前中断与持久接纳后传输失败的不同语义。Current 文件本身不修改。

复核的当前 Change 准入由同一 Host 校验函数供 Turn 登记和结果上报复用。登记时在现有 execution_registry 停止互斥锁内读取当前 runtime 并校验，持锁到 Session Turn 接纳结束；Stop 先赢时由 fence/AwaitRun 拒绝，登记先赢时由既有 Stop 取消。此规则仅由 EvidenceReview 能力组合选用，普通 worker 的 AwaitRun 对话保持原语义。
