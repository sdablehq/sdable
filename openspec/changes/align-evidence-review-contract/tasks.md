# Tasks

> 2026-10-13 Evidence 阅读契约修订：本 Change 的相关 delta 已更新为提交者/复核者 `summary`、删除当前 `admission`、仅展示当前适用证据及按需展开长文。详见 [本轮设计](design-evidence-reading.md)、[本轮 coverage](coverage-evidence-reading.md) 与 [实施验证](implementation-evidence-reading.md)。本轮工程实现和目标整合单列在末节；此前任务勾选、测试结果与旧阅读设计只证明当时版本，不证明新增行为已实现。

> 2026-10-12 后续 Proposed 归属：“Ready 支持精确 Candidate 的批量返工意见”完整 Requirement已转交 [simplify-acceptance-controls](../simplify-acceptance-controls/proposal.md)。本 Change 撤下对应 delta；下文旧设计、任务及验证保留为原阶段记录，不证明意见不阻断、执行生命周期锁或新增来源诊断已经实现。相关后续 coverage 与 Current 推广由新 Change 收口。

> 2026-10-12 Proposed 条款接管：ready-acceptance 的“Ready 来源于精确密封的 Candidate”“Human Accept 明确且可恢复”“Ready 按明确触发提供统一验收资格”“Accept 在目标写入边界重新检查”四个完整 Requirement 及对应改名已转交 allow-accept-after-basis-change，本 Change 撤下对应 delta。下文涉及这些条款的计划与结果保留为原阶段记录，不再构成当前 Proposed 定义，也不能证明新基础变化流程已实现；后续实现、coverage 与 Current 推广由新 Change 收口。本 Change 其他差量与历史证据保持原范围。

本清单为2026-10-04统一方案的待实施与待验收项；旧阶段完成项及实际失败保留在verification.md、integration.md、conversation-placement.md。初始 Spec 提交未实现下列行为；2026-10-05 按正式实现与分层证据更新。实现项勾选只表示相应代码和所列 Core/Host/浏览器检查已收束，不等于 L1、原生或 Human 验收。未勾选项的已实现部分与缺失证据见 coverage.md 和 implementation-verification.md。Current不在本轮推广。

## 1. 公共模型与 Core（A）

- [x] 1.1 沿用工具/Review/Ready身份，定义一次完整codebase+全部R+可选binding feedback；Host派生R三态，不新增活动态。
- [x] 1.2 删除逐R结论复制成所有Binding verdict的新写入路径，保留历史读取与真实来源；无R/无材料/全可信仍独立审代码。
- [x] 1.3 Core Candidate/Ready移除R全绿门禁，保留精确代码通过、材料/引用完整性、适用Gate、无Human执行blocker。
- [x] 1.4 Accept消费Core capability并重查完整basis，保存呈现依据，R结论不改绿；保留Rework/Definition和目标Git恢复。
- [x] 1.5 公共Action结果sourceTurn、Ready requesterTurn、Review环境/结果及Host轻量投影接口由A收束，C/B只消费。

## 2. 历史数据（A主layout，B主runtime）

- [x] 2.1 A登记唯一layout6→7并精确转换Review、Action/Ready来源、Accept依据及实际历史/导入payload；旧代码/来源未知不伪造。
- [x] 2.2 B以冻结10来源实现runtime10→11、Option Node基础及邻近测试；历史Some原String保留，旧9→10不使用可变current decoder。
- [x] 2.3 A在layout7同一SQLite事务调用B converter，提交layout7/runtime11及业务数据；统一登记义务，不另派重复runtime转换。
- [x] 2.4 验证各相邻步、事务失败/原件保留、重启续行、二次打开、业务回读、Basis/Capture/Evidence身份不变；区分fixture与真实来源。

## 3. 环境（B）

- [x] 3.1 修复Host空services提前返回，先保存并回读现有Basis；空图无Node/Bundle安装依赖，不新建Binding。
- [x] 3.2 空选择跨Node/默认/选择更改、重启和Resume保持；非空服务资格、停止清理与重新冻结规则不放宽。
- [x] 3.3 将旧review context迁至单一runtime owner/factory，供worker/reviewer/status使用三层事实；删除旧平行入口，不新探测。
- [x] 3.4 通过A公共context保存当轮事实；动态变化不改Review历史或材料适用性；工厂接线交C拥有的agent_turn_execution完成。

## 4. Host复核与 Ready（A）

- [x] 4.1 删除旧部分结果入口后接入唯一完整MCP Schema、reviewer独占准入、完整校验及原子保存；错误纠正、幂等和冲突可测。
- [x] 4.2 代码否定completed/continue交还真实requester，代码通过继续Core；失败/失效与语义否定分开。
- [ ] 4.3 同输入复用、零R与可信材料不跳审、暂停不自动续跑、保存后断连及Host重启沿既有恢复。
- [x] 4.4 A删除admit_evidence_bindings专用可达后端链和canAdmit投影，保留历史Human Action及独立Capture路径。
- [x] 4.5 共用rules/running/reviewer指令统一代码审查范围、可行自主验证、R限制及Human独占blocker边界；不靠Prompt替代权限证明。

## 5. 结果来源与 blocker（A模型，C生产/消费）

- [x] 5.1 C在真实report_blocker边界原子保存needsInput与sourceTurn，不改receipt创建来源和既有Turn.action_execution_id含义。
- [x] 5.2 A在Ready接纳保存requesterTurn并用它关联最终结果；与C串行适配ensure_implementation_receipt相关调用。
- [x] 5.3 当前attention由同一结果来源投影；聊天和运行Tab共用处理入口，不从正文/时间/最后消息补关联。
- [ ] 5.4 验证新建/复用/跨Session/续跑、终态后needsInput保留、原子失败重试、重启、历史NULL和旧Turn不展示新结果；保留Definition结算/中断围栏回归。

## 6. 阅读体验（C）

- [x] 6.1 Draft平铺；Running/Ready所有R Tabs三态、窄屏换行、键盘可用。
- [x] 6.2 E按证据序号命名，内部类型/当前R来源/自身限制/定点feedback；R总体理由在R层；多E共同证明不造E门禁。
- [x] 6.3 单一预览/完整阅读入口；删除重复补正区和前端确认Evidence全部可达状态/props/callback/invoke。
- [x] 6.4 R/E切换及后台更新保留全部草稿、有效选择和阅读位置；历史与原件仍可达。
- [x] 6.5 reviewer归档附近正式只读view、代码原因优先、R定位链接及历史适用性；rail轻量代码tag与Session活动分开。
- [x] 6.6 worker/reviewer/R各入口消费A同一回执，旧响应、历史不可用、只读重取、焦点返回和无写入均有验证。

## 7. 收束与证据（各负责人，root协调）

- [x] 7.1 共享接口先合并，逐批明确文件owner；负责人委派有限独立worktree子Agent，禁止并行修改同一规则/共享文件。
- [x] 7.2 各批检查文件行数，达到门禁按责任拆分，明确生产者/消费者/依赖；不压行或仅搬include。
- [ ] 7.3 按coverage运行最小Scenario集合；完整Core/Host/build走Catalog，记录实际失败，不改无关断言制造通过。
- [ ] 7.4 运行真实Provider完整上报→worker修复或Ready、无R、有/无Preview、暂停/恢复和新blocker来源路径；Provider隔离历史阻塞单列。
- [ ] 7.5 原生App验证三处同源、R/E阅读、窄屏/键盘/现场及blocker同一Human入口；fixture不替代原生。
- [x] 7.6 检查旧入口/旧Schema/部分提交/聊天结果解析/重复R-to-E投影零残留，保留允许的历史与Capture读取。
- [ ] 7.7 OpenSpec、Scenario coverage和Current/delta/实现对齐；审staged diff后每批边界清楚commit，未验证范围保持可见。
- [ ] 7.8 若将来进入Human Accept/Current收口，独立取得明确决策与真实行为证据，完整推广并归档；本Spec commit不执行此项。


## 8. 本轮界面反馈（用户明确授权，原完整验收暂缓）

- [ ] 8.1 修正 Host 空回执误判，覆盖真实空/Prepared/settled 与读取失败边界。
- [x] 8.2 验收禁用原因仅 hover/键盘展示，操作区横排且刷新不跳高；人读提示不泄露内部 effect 模型。
- [x] 8.3 返工直接打开整体意见弹窗，复用逐项/整体同一草稿，保存/提交失败可见并保留现场。
- [x] 8.4 reviewer 归档附近垂直紧凑入口、无遮罩就近 Popover，复用正式读取与只读内容。
- [x] 8.5 完成相称定向回归、类型/构建、Spec/coverage、审 staged diff 与独立提交；保留旧失败及尚未执行层。

8.2–8.4 的勾选仅表示本轮实现与组件 fixture 定向验证完成，8.5 仅表示有限工程集成收束；不表示原生、真实 Provider 或 built-app 端到端验收。8.1 缺完整 Host preflight 的空/Prepared/settled/读取失败直接调用证据，继续未完成。`human proof and ready presentation` 本轮 built-app exit 1 原样记录；7.3–7.5、7.7–7.8 未因此完成。详见 implementation-verification.md 本轮末节。

## 9. Ready 原子完成修复（用户授权）

- [x] 9.1 复用 Core 各所属事实的同一事务一次保存 Ready、ImplementChange 完成和 ReadyRequest 成功，唯一结果构造保留原请求来源。
- [x] 9.2 删除 Host 成功后分离补写入口，保持 continue/失败/Stop/查询幂等。
- [x] 9.3 邻近测试证明成功、任一相关 SQL 写入失败回滚、提交后无回传的生产 restart 回读与当前 Candidate 本问题相关 Accept 预检；真实 Agent/native 限制另列。
- [x] 9.4 定向测试、Spec/coverage/格式/行数验证、精确 staged 审查和 commit；独立 CR 通过前不合并。

9.1–9.4 仅表示本批P1修复、生产事务/恢复与相称工程收束。当前Candidate通过完整applicable_accept_basis消费链；完整compute_accept_preflight_with_runtime、真实Provider/native未执行，8.1仍未完成。独立CR在正式commit后执行；此勾选不代表合并、Human Accept或Current推广。


## Layout 7 integration

- [ ] Preserve init 6→7 identity and its layout6-only display baseline; register unique 7→8.
- [ ] Admit both exact historical7 producers, preserve facts and reject missing/conflicting execution identity before mutation.
- [ ] Execute adjacent, multi-step, failure/restart/re-read and stale/sealed request recovery tests; retain unrun native/Provider limits.
- [ ] Strict Spec, coverage, format, line checks and precise integration commit for independent review.

## Requirement 页签浅底状态签（用户选定样式）

- [x] 补充既有 R 阅读与窄屏 Scenario 的状态签、主题和选中态分工，不新增 R 状态。
- [x] 复用 DocumentTabs、Fluent 图标入口和主题 token，完成三态浅底状态签。
- [x] 完成生产组件八组主题/语言/宽度检查、Spec/coverage 检查及类型诊断差量对比；记录原浏览器装配和全仓类型/构建失败，详见 coverage.md 本批记录。

本批只收束页签展示；不改变上文未完成的原生、真实 Provider、治理收口或 Human Accept 验证状态。

## Requirement 状态签归属间距

- [x] 在既有 R 页签 Requirement 与窄屏 Scenario 中明确标题和状态签的成组关系。
- [x] 使用现有间距 token 缩小组内距离、增加组间距离，验证中英文、明暗主题和窄屏的完整分组与既有交互。

## Accept 资格与点击闭环（2026-10-09）

2026-10-09 完成 Spec；2026-10-12 用户授权按 Spec 施工、6.1-sol 子 Agent 分工、独立上下文 CR 和无本次未解决问题后合并 init。随后明确选择“先完成代码与 CR，保留原生待验”。其他章节既有完成状态和证据原样保留，不用于证明新增语义。

- [x] 完成 ready-acceptance 的 RENAMED/MODIFIED delta、统一设计和逐 Scenario 待验映射；通过严格校验、Current 场景保留审查、覆盖完整性与文档差异检查，提交本次 Spec。
- [x] Host 资格 owner 统一既有 Core capability、完整 preflight 与原因；绑定精确呈现依据、作用域与恢复计划，不新增持久实体或平行业务规则。
- [x] UI 共同 owner 合入本地草稿和操作占用及对应原因，Board/详情消费同一结果；普通后台读取保留仍适用结论。
- [x] 删除按钮固定周期全量检查；接入初次/重入、相关内部事实、点击及既有失败重试，外部修复后同 Revision 重入重读；无新增 Git watcher、常驻复检按钮或 hover 检查。
- [x] 收束点击到派发的等待链与 per-Change 排他：立即占用、一次复检后继续、依据不改绑、后台不抢占、错误不静默、回传未知只查既有执行。
- [x] 收束独立 CR 的统一问题清单：Session 通知作用域、暂停读取后的必要补读及逐通知消费、原生后置条件从持久 integration commit 读取；三个独立 reviewer 复审均无剩余本次 P1/P2。
- [x] 执行 Catalog Core/Host、前端构建、最小组件回归、OpenSpec 和 Scenario 校验，完成独立 CR；保留完整 Run 的非本次路径失败及未执行后续步骤。按下方验证记录与 Git 提交收束工程改动，init 合并状态以 Git 为准。
- [ ] 验证真实 Agent 形成 Ready 后的原生 Board/详情路径、外部 Git 清理重入、连续点击及真实 Accept/恢复。当前 Registry 不可达且 Connector catalog 为空；用户已选择待验，本次不扩展交付环境。
- [ ] 取得剩余原生与真实 Agent 证据后，完整推广已成立 Requirement、保留未改 Scenario 并清理相应 delta；本轮不把代码合并或 fixture 通过当作 Current、Human Accept 或发布。

## 返工意见可选一致性（2026-10-12）

- [x] 核对 Current、active delta、UI、Host 与 Core；确认非空意见门槛仅由前端额外引入，补充空意见 Scenario 与 coverage。
- [x] 移除前端非空意见门槛，保留加载、Candidate 与提交中约束，复用现有草稿保存和 Rework 链路。
- [x] 执行空意见、纯空白、仅逐项意见与失败重试回归、类型检查、OpenSpec strict 和 Scenario coverage；结果与边界见 [修复验证](verification-rework-optional.md)。
- [ ] 原生 App 与真实 Agent 空意见返工验证；本轮组件测试不替代该证据，也不推广 Current。

## 详情代码复核摘要（2026-10-12）

- [x] 核对 Current 与 active delta，记录已确认的 Running 起点、位置、紧凑视觉及状态边界，补充 Scenario 与 coverage。
- [x] 复用 Core 结果选择和 Host 目录读取，提供与分页独立的摘要；复用共享只读浮层并接入详情。
- [x] 验证代码与 R 独立、历史和未知、失败恢复、新一轮活动、无 R、精确阅读及跨 Change 迟到响应；Host 6 项、浏览器 17 项及基础检查通过，保留整组浏览器入口失败，见 [摘要验证](verification-code-review-summary.md)。
- [ ] 原生 App 与真实 Agent 验证；组件或 Host 单测不替代真实证据，本轮不自动推广 Current、Accept 或发布。

## Done 需求与验收去重（2026-10-13）

- [x] 核对 Current、active delta、进度与历史 owner，补充 Done 阅读 Scenario 和 coverage。
- [x] 删除 Done 的验收进度展示、完成标题分支与专用文案，保留 Ready 实际执行与恢复入口。
- [x] 执行相称的组件检查、既有 33 项回归、类型与 Catalog 构建、OpenSpec strict 和 Scenario coverage；结果与边界见 coverage 的同名小节。
- [ ] 原生 App 与真实 Agent 验证；组件检查不替代这些证据，不自动推广 Current。

## Evidence 摘要与当前材料阅读（2026-10-13）

本节是本轮独立范围；勾选仅表示相应工程实现及所列定向证据，不表示真实 Agent、原生、Human Accept 或 Current。上文旧任务勾选不证明新增规则已实现。设计见 [design-evidence-reading.md](design-evidence-reading.md)，逐 Scenario 映射见 [coverage-evidence-reading.md](coverage-evidence-reading.md)，准确命令、版本和基线失败见 [实施验证](implementation-evidence-reading.md)。

- [x] 核对 Current、active delta 与提交→Core→投影→UI 链路，归集问题并形成单一 Proposed 契约及 coverage。
- [x] Core/Host 统一 Evidence、Capture、Codebase/R 的 summary 输入/输出与校验；删除当前 contentSummary 自动生成/读取回退，纳入既有幂等冲突和完整原子保存。
- [x] 在实际 owner 核对当前版本与精确旧来源，登记连续 11→12；保留 init 的 10→11 身份，并用邻近用例覆盖当前/历史/回执/ReviewInput/Accept 依据的真实格式、摘要身份、失败回滚、重启和业务恢复。真实来源与跨存储验证仍按下项待验。
- [x] 删除当前 admission 字段、枚举、信任判断、重置与投影路径，历史定义只用于受控转换和历史回读；确认 source、Capture 采集与实际提交来源仍准确。
- [x] 当前材料投影复用 ReviewInput 选择，失效关联退出且不变成未关联；保留多材料与跨 R 用途，保护历史和回执必要原件，不新增解绑或自动清理。
- [x] UI 默认显示对应 summary 与固定枚举，完整长文按需展开；删除 R 下历史材料/证明复核区域及专用可达接线，保留代码/reviewer/记录同源入口。
- [x] 完成本轮最小 Core/Host/生产组件定向执行与旧路径检查；版本化历史定义单列。合并态新增基线失败及首轮旧失败原样记录，用户选择不修复，未宣称 107 个 Scenario 全路径通过。
- [ ] 完成真实 Agent 与原生 App 验证并分别记录准确证据和剩余前提；fixture 不替代，缺失不能勾选已落地。
- [x] 完成必要基础检查的执行、最终差异独立 CR 和工程 commit 收束，按用户明确授权合入 init，实际状态以 Git 引用为准。用户取消本轮 Catalog，允许保留已记录基线失败；真实 Agent/原生待验，本轮不推广 Current、不推断 Human Accept 或发布。
- [x] 本轮 Spec 严格校验、Scenario coverage/保留/新增链接/diff 检查通过；本次仅规范 commit 收束此范围，旧产物链接与产品待验边界见 [验证记录](verification-evidence-reading.md)。


## 已完成复核跨规则升级保留（2026-10-14）

本轮由用户明确要求先 Spec、再 gpt-6.1-sol 施工、独立上下文 CR、主 Agent 工程验收。设计、问题归集和逐 Scenario 计划见 [规则升级修订](review-policy-stability.md)。

- [x] 先完成两个 active Change 的一致 delta、逐 Scenario coverage、严格校验与独立 Spec commit。
- [x] 在既有 Core owner 区分完整结果消费与未完成结果接纳，保留原规则溯源，删除已完成结果对当前规则的失效比较，并同步 Host 详情与轻量投影。
- [x] 验证历史通过/否定、真实输入变化拒绝、缺失/失败结果、未完成提交、新规则新轮次、精确 Candidate 的 Ready/Accept 及持久重启回读。
- [x] 运行相称基础检查、Spec/coverage 与受影响实现测试，记录现有失败；不修改无关断言或历史迁移身份。
- [x] 首轮独立上下文 CR 完成，归集多份历史评审的来源选择 P2；在第二批施工前补齐统一选源 delta 与五个 Scenario。
- [x] 原 gpt-6.1-sol 在既有 Core 事实边界统一 Candidate/Ready 请求选源，迁移代码摘要、R 与 Ready 复用消费者，验证多记录、拒绝与重启路径；独立复审后由主 Agent 核对最终证据并 commit 收束。
- [x] 运行真实 Codex ACP/MCP 新轮次提交与持久回读路径，记录原始来源、完整结果与调用回执；最终源码接入统一选源后再次通过。主 Agent 精确复跑多份旧规则 Ready SQL 重开及 Host preflight。
- [ ] 原生 App 观察旧规则 Ready 展示与验收检查；本轮测试 Registry 连接拒绝，未运行该层，不由 fixture、真实 ACP/MCP 或 commit 替代 Human Accept、Current 或发布。

## 返工意见入口收敛（2026-10-14）

- [x] 按用户确认先更新两个既有 delta 与 coverage，明确返工弹窗为唯一意见编辑/保存入口，并保留已有逐项意见及原 Candidate 归属。
- [x] 删除独立按钮、逐项编辑状态和保存入口，复用现有弹窗草稿及提交链路；不改变 Core/Host 或持久数据。
- [x] 浏览器回归、OpenSpec strict、受影响 Scenario coverage 与旧入口扫描通过；Catalog 前端构建已运行并保留既有 TS2345 失败。用户明确允许保留该失败及原生/真实 Agent 待验，仅对本次文件做工程 commit 收束；准确记录见返工意见入口验证文档。
- [ ] 原生 App 与真实 Agent 路径分别取证；本轮不因浏览器或工程结果自动推广 Current、Human Accept 或发布。

## 复核与证据阅读层级（2026-10-15）

- [x] 按用户确认方案先同步展示 delta、共享原件阅读条款和 Scenario 映射；不推广 Current。
- [x] 复用既有提示、折叠、按钮、完整原件阅读器，调整同一 R 内结论与材料层级及摘要缺失语义。
- [x] 删除中间预览和重复查看入口，检查选择、展开、原件错误／重试与焦点恢复。
- [x] 在完整应用页面检查实际布局、明暗主题和窄屏；执行 OpenSpec、Scenario coverage、类型、构建及相称组件验证。执行完成不表示所有检查通过；基线失败见记录。
- [x] 使用两个独立上下文的 gpt-6.1-sol subagent 审查，由主 Agent 核验页面及结果；首轮及最终增量复核均 0 findings。
- [x] 按用户“保留这些失败，仅提交本次改动”的明确授权，保留全部失败及待验记录，审查 staged diff 并仅提交本次 26 个文件。

用户允许不执行端到端测试；原生 App、真实 Agent、Human Accept 与发布不由本轮页面检查推定。准确范围和证据见 [本轮记录](verification-review-reading.md)。

## 阅读条款 Current 移交（2026-10-15）

- [x] 按用户“合并并推广”授权移交本轮选定的完整条款，撤下对应 active 块；其余任务和历史验证保持原状态。
- [x] 记录同一阅读职责的依赖闭包、43 个 Current 场景的精确关联及两项缺映射，不把结构关联当作执行结果。

范围、集成状态和未验证层级见统一推广记录。


## Blocker 来源行移除（2026-10-17）

- [x] 按用户授权更新既有展示 delta 与 coverage，区分来源显示和持久来源身份；Current 尚未推广。
- [x] 删除 Chat/Runtime blocker 来源行及失去用途的导航接线，保留 Composer 跨会话来源标识。
- [x] 完成 OpenSpec 1.10.0 strict、受影响 Scenario coverage、前端类型与既有 blocker 浏览器回归 12/12 PASS；截图确认来源行移除。原生/真实 Agent 未执行，见 [本轮验证](verification-blocker-source-row.md)。
- [x] 审查本次差异，按单一工程 commit 收束本轮文件；提交身份以 Git 记录为准，不推断合并、Current、Human Accept 或发布。

## Blocker 标题与分隔层级（2026-10-17）

- [x] 先更新共享展示 delta 与三个重复携带旧条款的 active delta，保留既有 Current Scenario；不推广 Current。
- [x] 使用既有字号、间距与边界样式突出事项标题，以内部留白和条目边界区分层级。
- [x] 整合 init 的来源接续 fixture，完成 OpenSpec、Scenario coverage、类型、既有 blocker 回归 13/13 和八组页面检查；另有一项历史测试在 init 同样失败，原样保留，见 [验证记录](verification-blocker-hierarchy.md)。
- [x] 收束组合差异与验证记录并审查提交范围；提交和 fast-forward 集成身份以实际 Git 历史为准，不推定 Current、Human Accept 或发布。

## MCP 结果契约衔接（已推广 Current）

- [x] 本次 MCP 结果、拒绝／异常资格与诊断投影已实施并收敛到 Current；执行证据与仍保留的失败、未验证范围见实施记录。本项不完成本 Change 的其他任务，不表示全部 Catalog、所有 Provider 或 Native Cua 已通过。
