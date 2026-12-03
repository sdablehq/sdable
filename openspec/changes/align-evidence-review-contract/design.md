# 统一复核的最小执行合约

> 2026-10-13 Evidence 阅读契约修订：本 Change 的相关 delta 已更新为提交者/复核者 `summary`、删除当前 `admission`、仅展示当前适用证据及按需展开长文。详见 [本轮设计](design-evidence-reading.md) 与 [本轮 coverage](coverage-evidence-reading.md)。本轮仅交付 Proposed Spec；此前任务勾选、测试结果与旧阅读设计只证明当时版本，不证明新增行为已实现。

> 2026-10-12 后续 Proposed 归属：“Ready 支持精确 Candidate 的批量返工意见”完整 Requirement已转交 [simplify-acceptance-controls](../simplify-acceptance-controls/proposal.md)。本 Change 撤下对应 delta；下文旧设计、任务及验证保留为原阶段记录，不证明意见不阻断、执行生命周期锁或新增来源诊断已经实现。相关后续 coverage 与 Current 推广由新 Change 收口。

> 2026-10-12 Proposed 条款接管：ready-acceptance 的“Ready 来源于精确密封的 Candidate”“Human Accept 明确且可恢复”“Ready 按明确触发提供统一验收资格”“Accept 在目标写入边界重新检查”四个完整 Requirement 及对应改名已转交 allow-accept-after-basis-change，本 Change 撤下对应 delta。下文涉及这些条款的计划与结果保留为原阶段记录，不再构成当前 Proposed 定义，也不能证明新基础变化流程已实现；后续实现、coverage 与 Current 推广由新 Change 收口。本 Change 其他差量与历史证据保持原范围。

状态：Proposed。2026-10-04方案替换本Change先前的结果语义设计；先前施工和验证原文保留于verification、integration及conversation-placement记录，不作为新行为已成立的证据。本轮只写Spec，不修改行为代码。

## Context

### 运用第一性原理：有边界的问题归集

| 问题组 | 表面现象与触发证据 | 最早可控边界与统一修法 |
| --- | --- | --- |
| 代码与证明混为一个门禁 | Core evidence/review.rs的finish_requirement_review把R的approved/reason复制给每个Binding；candidate.rs用fold_requirements全部satisfied封Candidate；Host evidence_review.rs在R全可信或无绑定时早退 | Review持久模型明确代码结论、R综合结论和E定点意见；Candidate只消费精确代码通过及其他独立条件，不把R全绿当门禁 |
| 真实来源与正式结果分离不完整 | 已有ReadyRequest保存requester_session_id；一轮Review仍只保存逐Binding输出；旧来源链不能承载代码结论 | 复用既有Review和Ready，完整上报并原子保存；新ReviewInput.requirements决定应有R，包括无Binding的R |
| 空选择未持久，环境层次混淆 | attempt_runtime_lifecycle.rs在selected_services为空时早于create_runtime_basis_with返回；evidence_review/context.rs缺Basis退回runtime.services(project)；status的选择解析另有空选择信息 | RuntimeBasis建立路径先保存空图；runtime owner统一factory同时服务worker/reviewer/status，不新增store或探测 |
| 聊天缺少已存在blocker | 只读真实记录显示worker Turn终态、assistant锚点存在，但未有相应Action关联；ImplementChange有当前needsInput及humanBlockers。聊天依赖Turn.action_execution_id和receipt.sessionId，运行Tab直接读runtime attention | 持久保存本次结果真实来源Turn；创建者与报告者分离。不能把既有Turn结算字段当纯显示字段，也不能在UI按同Change或最后消息补关联 |
| R/E展示混层 | ChangeVerification聚合R reason/gaps和全部E limitations；E tab按类型命名；独立确认Evidence仍可达 | R拥有综合反馈，E拥有当前Binding自身信息；R/E tabs保留编辑owner，删除专用确认链 |
| 结果与会话活动混投影 | 既有summary/navigation从逐R和failure聚合状态 | Host只投影正式Codebase与适用性；Session表达活动，三处阅读与worker回执同源 |

复核失败与缺少原生观察不得混淆。已观察实现失败进入代码审查；没有相应观察只影响R证明结论。真实样本仅证明上述断点，不能替代修复后的原生或真实Agent闭环。

### Current、active delta与唯一归属

| Capability / active Change | 本轮方式与存续范围 |
| --- | --- |
| trusted-evidence-candidate-gate | 修改可信来源/R结论、综合复核、代码复核、Candidate及Human历史边界，保留完整存续Scenario；删除独立批量确认Requirement |
| ready-acceptance | 完整保留精确Candidate、目标Git安全、显式Accept/恢复和幂等查询；改变R全绿门禁并保存Accept呈现依据 |
| change-workspace-presentation | 修改R/E组织、缺口来源、原始承诺和稳定现场；存续读/折叠、异步读取、返工草稿及导航Scenario全部保留 |
| agent-activity-presentation / agent-conversation-presentation | 前者拥有正式view/tag；后者拥有实际结果Turn导航和共享blocker内容；不解析Provider正文 |
| managed-execution / agent-conversation | 前者增加有限ImplementChange结果来源；后者现有Turn.action_execution_id/终态回执语义不变，不重写整个Action系统 |
| align-evidence-review-contract | 唯一完整代码/R结果、Ready/Accept及公共投影定义 |
| clarify-preview-runtime-configuration | 新增workspace-runtime及runtime10→11 delta；其service-configuration已与guard-preview-bundle-uninstall协调的停止/重新冻结/单版本规则不改 |
| group-evidence-review-sessions | 保留实际requester来源和只读列表；移除重复的Agent语义复核MODIFIED块，完整存续Scenario由本Change保留；受限工具准入引用主完整结果合约 |
| permission/history与storage active工作 | 当前基线layout6、runtime10；保留3→4→5→6及9→10的真实来源和步骤身份，不重编号、不猜导入来源 |
| 其他历史/流式/错误工作 | 使用现有查询、事件和错误封装，只改被触及的边界，不扩张为全量修复 |

## Goals / Non-Goals

最小闭环是worker请求精确Ready → Host绑定独立reviewer → reviewer一次报送代码与全部R → Core原子保存 → 代码否定交还实际worker或代码通过后检查Candidate/Ready → Human看到真实结论和限制后明确Accept/Rework。无R与无服务同样可以运行此闭环，缺观察仍可如实保留。

不新增Change阶段、R复核运行状态、E独立通过门禁、A2A调度系统、外部结果Store或聊天推理fallback；不自动续跑暂停工作，不擅自补观察、不扩大冻结承诺。Provider材料只读隔离、真实协议协商、原生App和真实Agent仍须分别取得证据；历史阻塞不能由Spec或fixture宣称已解决。

## Decisions

### 1. 成熟方案与最小责任边界

GitHub的受保护分支规则将审查批准绑定到可复核的最新提交，过期批准不得授权变化后的材料；Checks将执行状态与正式结论分开。本方案借鉴精确材料适用性与活动/结论分离，保留SDable Core为Candidate/Ready权威、Human为Accept权威，不复制远程PR/CI基础设施。[GitHub审查规则](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/available-rules-for-rulesets)、[Checks状态与结论](https://docs.github.com/en/rest/guides/using-the-rest-api-to-interact-with-checks)。

现有MCP工具已有受管身份、结构化输入、错误和持久回执；完整A2A Task/Artifact或另一个调度器没有独立部署需求。继续用sdable_submit_evidence_review；普通文本、final JSON和Provider完成不能成为第二结果权威。此选择复用先前设计已调查的协议边界，不新增Provider专用格式降级。

### 2. 一个正式提交，三个不同含义

沿用最邻近的verdicts与approved字段，不为了UI三态引入另一组正式枚举。逻辑形状为：

    {
      "codebase": { "approved": true, "reason": "本Change代码及必要关联上下文的审查依据" },
      "verdicts": [
        {
          "requirementKey": "R的权威标识",
          "approved": false,
          "reason": "尚缺真实原生观察；已执行材料只证明局部逻辑",
          "evidenceFeedback": [{ "bindingId": "本R的当前Binding", "reason": "该条材料的具体问题" }]
        }
      ]
    }

codebase与全部verdicts一并提交。codebase只审本Change与必要关联上下文；确知未实现承诺属于代码问题，缺观察不自动属于代码问题。每个权威R必须有且只有一个非空理由，零R用空集合，无Binding的R不能省略；feedback可省略，出现时唯一、非空且必须属于该R选中Binding。没有E层approved字段，不以feedback产生新资格门禁。

| 层 | 权威表达与消费者 |
| --- | --- |
| 代码结论 | Review内正式approved/reason，Core Candidate/Ready消费；历史无字段为无正式结论 |
| R结论 | 当前适用正式approved=true为已通过，false为未通过；无当前适用结果为未验证。证明不足和已观察失败均可false，但reason明确区别 |
| E反馈 | 每R内可选bindingId/reason，仅定点解释；多E共同证明R，R reason不复制到每E |
| 活动 | 现有Session/Turn，不上报新的R运行态 |
| 来源/接纳 | HostProven、历史HumanAdmitted等原事实保留；不变成代码通过、R自动通过或HumanAccept |

Host从受权调用Session/Turn及Review绑定派生Project/Change/Attempt、Ready、requester、材料和POLICY。Core同时校验当前语义输入、全部R、反馈归属并保存；同内容按R/Binding身份规范化幂等，不因顺序改变而冲突；冲突拒绝，参数错误可在有效本轮纠正。提交失败不留半份代码/R结果。

历史BindingVerdict仍按其原格式和来源可读，不把由R复制的旧数据重新认定成新E定点意见或新正式Codebase。旧Human来源保留，不能旁路新代码门禁。

### 3. Ready和结果交还

| 已发生事实 | 原Ready请求结果 | 后续边界 |
| --- | --- | --- |
| reviewer仍执行 | working | 同键只读查询，活动看Session |
| 完整codebase=false | completed/continue | 保持Running；原正式原因交还真实requester，按现有执行能力修复 |
| codebase=true且R有否定/未验证 | 继续Core密封条件 | R本身不拦Ready；保存具体原因/限制 |
| 代码通过但精确材料/适用可选Gate不满足 | 现有结构化后续结果 | 不伪装代码或R拒绝；等待相应边界处理 |
| 未有完整结果、Provider/提交/保存失败 | failed + 原诊断 | 不要求改证据、不累计Human blocker；按原失败恢复 |
| 精确输入已变化 | failed + 不适用原因 | 旧结果留历史，新材料可新一轮 |
| Human暂停 | 保留可读结果，不新派发 | Stop fence与显式恢复继续有效 |

无R、无Evidence、全部Host/Human可信材料均不能跳过独立Codebase复核。相同有效输入已有正式结论应复用，不重复抽样直到通过；worker实际修复新材料后可新请求新复核。结果保存优先于后续Provider中断，重启仍遵守现有“持久目标Ready才恢复ready，否则失败”的规则，不偷偷完成剩余步骤。

Candidate包含精确Review和R结果依据；Core独占判断，UI只消费decision，外部preflight可以缩小允许但不能扩大。Accept在既有操作/目标写入边界重查精确basis，并将当时呈现给Human的代码/R结论、原因、限制绑定到Accept记录；这记录确认对象，不声称观察了Human阅读行为，不增加逐R强制确认步骤。Accept不改R结论。已知未实现承诺须Rework或Human明确Definition修订，不能在Current推广时伪装完成。

Accept 恢复继续使用同一持久 progress 的 command、revision 和 Effect 回执。材料变换尚未开始时重查当前输入；Archive/Commit 已进入有回执的受控执行后，原始复核指纹不再代表 Effect 后的文件状态，恢复按已保存呈现依据和既有 Effect/目标 Git 后置条件进行，不能覆盖原快照。升级前已有计划的新呈现依据为未知时，仅允许同一历史计划按原恢复条件继续记录，不允许新 Accept 使用空依据，也不猜造已展示结论。

### 4. 结果来源和 attention

ActionExecution.sessionId是receipt创建来源；Turn.action_execution_id承担已有终态后处理和修订围栏。两者都不能代替本次结果实际来源，且保持原语义。

最小新增事实仅为ImplementChange结果上的可空resultSourceTurnId，以及ReadyRequest接纳时的可空requesterTurnId。Host从真实调用guard派生；sourceSession从canonical Turn归属投影，不持久复制。report_blocker在同一结果事务保存needsInput、事项与来源；Ready结果使用持久ReadyRequest实际requesterTurn。创建、复用、跨Session和续跑不得丢来源。定义修订等触及同一ensure_implementation_receipt调用方仅作必要接线，不扩为通用Action关系系统。

Core/Host runtime的attention单向读取Action结果与Turn来源，前端按真实来源呈现；provider Turn正常completed不完成ImplementChange needsInput。迟到回执或旧Turn不能覆盖新结果。旧来源NULL保持未知，运行Tab仍有合法处理入口，聊天不猜最后一个Turn。失败无部分来源，重试不重放Provider。

### 5. 环境factory与空Basis

B将现有commands/evidence_review/context.rs及测试移入最近Host runtime owner（拟control_plane/preview/environment.rs），删除旧同义入口。factory消费project、change与可选attempt，使未冻结时可读取Change明确选择；对外返回A拥有的最小ReviewPreviewContext扩展。其三层内容是Project配置、选择及其“已解析/已冻结”依据、当前已观察状态；不是三个新运行状态机。

worker、reviewer和status同源读取RuntimeStore、Binding及现有Browser buffer；不新探测、不自动启动。Web ready无frame仍Unknown，owner诊断保留Unavailable。每轮Review只保存当时context；复用结论忽略动态context变化，精确材料适用性规则不变。

空图也建立Basis，node_runtime_basis改为Option以准确表达不适用：仅新空有效图写None；非空实际执行必须由真实Node basis产生Some(digest)。已有历史String一律Some(原字符串)，包括空图和空串，以保留历史字段、basis.digest与Capture适用性；空图是否不适用由effective_services为空判断，不因历史Some要求Node。历史非空Some("")表示原记录缺少真实Node身份，不补当前Node、不据此声明执行资格。

空Basis在Node、默认或Change选择后来变化时仍保持原选择；不得将空图当已停止非空图重新冻结。非空图确认全部停止与owner清理后使用当前配置的现有规则保持。worker可在现有权限内执行可行进程验证；缺Preview及缺观察列R限制，真正Human独占输入才blocker。

### 6. UI读取

Draft平铺。Running/Ready顶部R tabs编号+Host三态，窄屏换行，全量入口可见；选中R的Content完整展示，R整体reason/gaps只在R层。E tabs为证据序号，内部展示类型、当前R的来源/审核及历史Human接纳、内容、自身限制和定点feedback。预览/全文一个入口，不保留重复“需要补正”区。

删除独立admit_evidence_bindings的Core/Host可达专用写链及frontend按钮/props/state/desktop invoke；先清旧入口再接新结果消费。同名历史Action标签和仍独立的admitPreviewCaptureEvidence不按字符串批量删除，保留历史读取与Capture授权语义。

reviewer归档附近固定只读正式view与worker/R入口共享领域读取；代码结论/原因优先，R链接定位其tab，适用性来自Host。Rail仅代码tag，Session保留活动。普通聊天位置优化、原始技术详情与历史不可用独立入口保留；R/E切换不卸载草稿owner，保留有效选择、每R及整体意见和阅读位置。

## Migration Plan

当前真实registry为Project layout6与runtime10。Project物理owner仍为统一SQLite collection，现有layout2→3已经在同一事务转换runtime9→10，采用其既有合并提交模式。

1. A实现唯一layout6→7物理转换：在未发布staging DB的一个SQLite事务内转换完整Review、Action/Ready来源、Accept呈现依据及相关历史payload，并调用B的纯runtime10→11 converter更新configuration_values中runtime payload与schema version，同时提交layout user_version7。提交前任一失败整个事务回滚为layout6/runtime10；原活动collection及备份保留。
2. B拥有runtime10→11真实来源定义、converter、runtime类型和邻近测试。旧10必须以冻结shape/validator精确识别；旧9→10继续用既有规则追加diagnostic，不因current Option reader放宽缺失/null/错类型。所有历史String映成Some原值，既有JSON字符串表示、Basis digest、runtimeRevision、Binding digest、Capture verificationBasis和Evidence不变；不得调用refresh_digest。
3. 既有StorageUpgradePackage及Host串行选择layout相邻步骤。layout6→7的计划登记包含其拥有的runtime10→11相邻义务，实际写入仅由layout7事务调用converter一次；提交后重读layout7与runtime11完成两项版本核对。不能再排一个独立runtime发布步骤重复转换；重启以已提交正式版本跳过完成步骤。Split/更早来源逐段沿原链到layout6/runtime10再走该步骤。
4. A拥有layout7和共同registry初次接线；B提供runtime converter合约并在约定批次负责自己的runtime登记。共享registry/模块export/Project reader由A最终收束，禁止两个Agent同时修改；同一10→11步骤只有B一个转换实现，不出现第二执行器。
5. 历史无Codebase、实际结果Turn或Accept新依据均保留未知；不默认通过、不从正文补历史。旧格式只能经明确升级入口转换，正常读取不补默认回退。新建数据直接layout7/runtime11。
6. 必须有邻近可执行相邻测试：有实际basis/bindings/Capture的10来源、非空和空串来源、9→10→11连续链、失败无部分提交、重启续行、二次启动、业务回读及旧摘要不变。历史来源格式fixture不冒充真实生产数据库升级；native和真实Agent独立记录。

## 复用检查与实施所有权

| owner | 独占职责/主要文件 | 依赖与交接 |
| --- | --- | --- |
| A 负责人 | Core evidence/review及context公用类型；Candidate/authority/Ready gate；Action/ReadyRequest公共source字段；Project layout7及相关旧shape；Host evidence_review/submission/presentation、ready_request、candidate_gate专用admit删除；共用prompts、类型export、Catalog | 先定完整接口和原子语义；消费B factory/converter；自身review/Ready改动commit后交C需用的Host文件 |
| B 负责人 | runtime.rs/runtime_types及空图建立/恢复；attempt_runtime_lifecycle；runtime10→11与冻结10 validator；Host preview environment factory/status及迁移来的context tests | 消费A的ReviewPreviewContext公共DTO；不改Review结果协议；提出converter纯函数后由A layout事务调用；旧9→10身份不动 |
| C 负责人 | React/样式/i18n/desktop调用；review view、R/E tabs、rail/tag；report_blocker最近生产者和结果来源投影；agent_turn_execution整文件接线 | A模型/Ready commit后适配；B只提供factory调用改动输入由C在agent_turn_execution接入 |
| 串行共享 | agent_turn_tools、implement_change_execution、definition_revision、ready_request、storage_compatibility registry/exports、generated TS types与quality Catalog | 不按行号并行；每次明确唯一文件owner，先A规则/接线，再C来源生产消费，B runtime步骤提供输入后A集成 |

各负责人拥有规则与验收，并在root批次信号后委派有限、职责清楚且隔离worktree的成本均衡子Agent；本Spec阶段无行为施工。批次：①A公共模型/Core与迁移合约；②B环境纵向闭环及A唯一layout事务集成；③A Host Ready/MCP/投影与C结果来源、UI串行适配；④统一失败/恢复与真实Agent/native验收。不能发布中间只有半套结果协议的状态。

行为源文件修改后达到900物理行触发职责拆分、超过1000禁止；拆分后各行为文件控制在800非空行以内，不压格式。已核对ProjectEntry约872行，C须在添加入口前评估其真实职责，不能直接跨门禁；其他触及文件在各批开始时复查。仅为路径搬迁的include/helper不算拆分。

## Risks / Validation

- Provider材料只读隔离的历史阻塞仍存在。Host工具拒绝不证明Provider原生写隔离；真实挑战测试、协议能力与该阻塞记录独立，未授权的外部connector修复不纳入本轮。
- 新结构涉及真实历史数据。源定义、原子事务及升级后回读先于用户数据测试；不能因真实数据库不可用而声称生产升级通过。
- R未全通过的Ready必须可读。用同一次正式结果验证worker、reviewer、R详情和Rail，不以一致的fixture冒充真实Provider。
- blocker必须由实际producer建立来源，再验证消费者；直接注入聊天卡不能证明根因消失。
- OpenSpec strict、逐Scenario计划完整性、Current Catalog状态和实现检查分别记录。完整Core/Host/build经单一Catalog；本阶段不执行行为测试、不改变其断言或为计划造已通过映射。
- 原生App、真实Provider、有/无Preview、自主可行验证、暂停/恢复、Human Accept与Current推广各有独立证据边界，所有待执行范围保持待办。发现邻接问题只记录，不自动修复。


## 2026-10-05 Ready 操作与复核入口修正

用户在单轮原生观察后暂停完整验收，授权处理操作区、返工输入与归档附近的复核入口。统一问题清单：
1. Host preflight 把 Repository 的 Result<Vec<EffectReceipt>> 当列表迭代，Ok(empty) 也被误判 PendingEffect；隔离 App 只读 SQL 中回执为零。修复最近 Host 调用边界，真实 Prepared 阻塞及读取失败仍保留。
2. AcceptAction 每次刷新都在按钮旁插入检查/阻塞文字，造成卡片高度与按钮排列变化。原因改为按钮 hover/键盘提示，沿用既有当前身份、revision 与点击复检。
3. 卡片和详情返工只导航到需求页；在该页点击没有可见效果。复用 ChangeReviewEditor 的同一 Candidate 草稿 owner，整体意见改为返工弹窗，提交仍保存草稿后调用既有 Rework Host 命令。失败不能作为成功关闭草稿。
4. reviewer sessionActions 使用相对布局和横向完整摘要，并打开居中 modal。改为垂直紧凑的浮动入口和就近非模态 Popover，内容复用既有持久读取与 EvidenceReviewContent，不造第二结果源。

A 维护 Spec、审查与集成；Host 子 Agent 仅拥有 preflight 与其真实 Host 邻近回归；UI 子 Agent 拥有上述组件、调用方、样式和对应最小浏览器回归。使用项目已有 Base UI Tooltip/Popover 的焦点、碰撞和关闭语义；Context7 未注入，已核对 Base UI 官方文档与已安装类型。维持已有持久格式和生命周期。

验证范围固定为 Host 空/未完成/已完成回执与查询失败、UI 返工打开/取消/提交失败保留/提交到既有命令、操作行与 hover 稳定、复核 Popover 只读和现场保持，另做标准类型、受影响构建、OpenSpec 与 coverage 检查。不恢复上一轮 Provider/native 全矩阵，不把浏览器 fixture 当原生或 Human Accept。

## 2026-10-09 Accept 资格与点击闭环

状态：Proposed，仅 Spec。用户确认本节行为目标，实施及行为验证尚未开始；不据此记录产品内 Definition 确认、Ready、Human Accept 或 Current。修改本 Change 的 ready-acceptance delta：将「Ready 持续投影目标检出 preflight」重命名并完整改写为「Ready 按明确触发提供统一验收资格」，完整补入 Current 的「Accept 在目标写入边界重新检查」。其他 Requirement 不变。

### 运用第一性原理：同一调用链的问题归集

| 问题组 | 已检查的代码与触发条件 | 最早可控责任边界 |
| --- | --- | --- |
| 后台检查使按钮反复不可用 | useAcceptPreflightRefresh 每 5 秒刷新并先置 checking，AcceptAction 将检查原因并入 disabled；因此查询活动会清掉操作资格 | 资格读取 owner 分开保存查询活动与仍适用结论，改为明确触发，不把普通后台读取当业务拒绝 |
| 一次点击可能在读取竞争中消失 | 点击与后台 refresh 共用 requestSerial，后来的读取使前者返回空；AcceptAction 只在返回 eligible 时继续 | 同一 Change 的操作 owner 捕获一次点击，后台只读响应不能取代该操作；依据真正变化时明确拒绝 |
| 复检结束不能代表派发完成 | AcceptAction 的 onAccept 为 void，ProjectEntry 的 publishAction 使用 void dispatchAction；上层 projection 不可用分支可能直接 return，pending 操作类型未覆盖 accept | 现有点击到 dispatch/acceptChange 的等待链返回实际结果或原错误，入口占用延续到持久执行接管 |
| 可点条件与原因分散 | AcceptAction 的 preflight、ChangeLifecycleActions 的 capability/pending、ProjectEntry 的审阅草稿与运行可用性各自组合 | Host 汇总业务资格与原因；共同 UI owner 只合入本地草稿和操作占用，Board/详情使用同一组合结果 |

上述代码说明可发生的失效机制；本次未执行原生复现或修复后行为验证。根因定位在既有资格读取与操作派发边界，不扩为重写整个投影系统或 ActionExecution 生命周期。

### 复用检查与成熟方案比较

复用 Core capability、Host 的 compute_accept_preflight_with_runtime / AcceptPreflight、既有 ProjectProjectionCollection 及 projection invalidation、ProjectEntry 的 per-Change 操作占用和 AcceptProgress/ActionExecution。目标 Git 写入继续由现有 acceptance integration guard 负责；现有 Prepared 回执、独立代码结论、审阅草稿和结构化错误不另建权威。

TanStack Query 将可用数据与后台获取活动分开，并以可等待的 mutation 结果和回调承接完成或失败。这些成熟语义分别适合解决刷新导致抖动和异步操作被提前当作完成的问题；参考[查询状态语义](https://github.com/TanStack/query/blob/main/docs/framework/react/guides/queries.md)及[mutation 等待语义](https://github.com/TanStack/query/blob/main/docs/framework/react/guides/mutations.md)。本仓已有领域投影缓存、失效通知、操作排他和持久执行，不为本次增加 QueryClient、通用调度器或第二缓存框架，只在最近 owner 复用这些约束。

### 唯一读取与显示规则

Host 统一入口返回同一作用域、同一验收依据的 eligible 与已知 reasons，覆盖现有业务条件。Core 继续拥有 Ready/Candidate/capability；Host 拥有 Git、未完成操作、实际执行可用性等外部事实。不得在多个前端调用点分别重算这些业务规则或维护另一份原因优先级。

只有尚未提交到 Host 的审阅草稿及当前 UI 操作占用由共同 UI owner 收紧结果，并同时补入可读原因。已持久的草稿或操作事实仍由所属 Host/Core 读取。按钮不再接受来源不明的额外 disabled 布尔量而没有原因。

查询活动与业务结论不是新的持久状态。首次无结果、明确依据失效及读取失败时不可执行；同一依据仍适用的普通后台读取不清空上次结论。真实新阻断、失败或身份变化到达时，结论与原因一起更新。禁止用保留旧显示绕过 Host 拒绝。

| 触发 | 行为 |
| --- | --- |
| 首次显示或重入 Change/Board 验收入口 | 发起当前读取；Revision 未变也不能仅命中旧结果缓存 |
| 相关阶段或内部权威事实变化 | 复用所属 Project/Change 的既有失效通知；明确 basis 失效立即停止借用旧资格 |
| 本地审阅草稿或操作占用变化 | 共同 UI owner 重算本地收紧与原因，不为纯本地编辑重复执行 Git 全检 |
| 点击当前可用 Accept | 立即占用，捕获目标及依据，执行新读取，通过后继续同一次命令 |
| 检查失败后原位重试 | 保留现有失败恢复入口，只读重新查询，不创建 Accept |
| hover、键盘聚焦、普通渲染、无关活动或未变化心跳 | 只显示现有结果，不执行完整资格检查 |

同一作用域可合并并发只读请求，迟到响应按现有身份和 revision 围栏丢弃；合并不能让重入只返回旧缓存，不能让后台读取吞掉点击等待链。删除 useAcceptPreflightRefresh 的按按钮全量定时检查。共享 subscriptions 中用于发现内部投影版本变化的轻量机制保持独立，不在此扩大范围删除。

### 外部变化的有限可见性

不增加文件系统或外部 Git watcher。在同一页面停留时，外部 dirty/clean、分支或 HEAD 变化可能尚未反映在按钮上；这属于本方案明确接受的刷新边界。Human 清理目标后重新进入 Change 即获取当前资格，即使 Revision 相同也重读。旧允许状态被点击时必须新查；新查之后发生的竞态仍由 Host/Core 的命令与写入检查拒绝。

不新增常驻「复检」按钮，不要求先复检再点验收，也不增加每次窗口重新聚焦全检。保留现有仅在检查失败时提供的原位重试，以满足已有失败恢复 Scenario。

### 一次点击的完整交接

1. 点击开始即在共同操作 owner 占用被点击 Change，捕获 Project、Change、Revision 和原呈现依据；所有该 Change 的入口消费同一占用。该占用用于拒绝重复入口，不得使正在处理的同一次点击否决自身。
2. 新读统一资格。发现普通阻断就更新禁用与原因，不发命令；检查失败或依据改变则给出对应可见结果。当前选中 Change 改变不改绑目标。
3. 资格通过后调用原 Accept 或该 Change 的已有恢复入口，完整 await 派发链。后台读取只更新投影，不能因序号竞争使已接收点击返回空；命令前的真实依据变化仍须拒绝。
4. 操作占用到现有 ActionExecution/AcceptProgress 可接管时才交接，或在明确拒绝、失败、完成后结算。不能把复检结束、调用 void 回调或普通 projection 刷新当作操作已接管。
5. 已派发但结果不确定时只查询既有执行与回执，不自动重发。恢复继续遵守原计划、呈现依据、已结算 Effect 与目标 Git 后置条件；不重新要求已执行材料变换前的文件状态。

最小模型没有新业务实体、存储格式、迁移或 Agent 参数。生产者是现有 Host 资格与命令边界，消费者是 Board/详情，查询生命周期为一次读取，点击生命周期到既有持久执行交接，失败使用既有结构化错误和恢复。真实 Agent 形成 Ready 后由 Human 经原生入口操作的闭环仍需后续取得证据。

### 实施批次与验收边界

先由资格 owner 收敛 Host 业务结果及相关内部失效作用域；再由共同 UI owner 串行适配 Board/详情、草稿与点击等待链；最后运行最小 Host/组件/原生与真实 Agent 链路。共享接口完成前不并行改同一规则。触及行为文件时重新检查行数和拆分门禁；此处不预先授权其他重构。

覆盖计划见 coverage.md（内部记录未随公开源码发布），未实施项见 [tasks.md](tasks.md#accept-资格与点击闭环2026-10-09)，本次文档检查见 [verification-accept-interaction.md](verification-accept-interaction.md)。成功、业务阻断、读取/派发失败、重复点击、依据变化、回传未知及恢复分别验证。旧 fixture 的 PASS 和历史 Catalog 结果不能证明本节行为；Current 原有持续投影文字保留为当前基线，本 delta 明确提出替换，须完成实施及验收后再完整推广。
