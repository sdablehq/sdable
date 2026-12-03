# 统一代码与证明复核、Ready 边界及结果阅读

> 2026-10-14 规则升级适用性修订：已完成正式评审按精确输入继续适用，当前规则变化不追溯撤销旧结论。唯一相关差量和逐场景计划见 [规则升级修订](review-policy-stability.md)；Ready/Accept 条款同步在 `allow-accept-after-basis-change`，本轮不推广 Current。

> 2026-10-13 Evidence 阅读契约修订：本 Change 的相关 delta 已更新为提交者/复核者 `summary`、删除当前 `admission`、仅展示当前适用证据及按需展开长文。详见 [本轮设计](design-evidence-reading.md) 与 [本轮 coverage](coverage-evidence-reading.md)。本轮仅交付 Proposed Spec；此前任务勾选、测试结果与旧阅读设计只证明当时版本，不证明新增行为已实现。

> 2026-10-12 后续 Proposed 归属：“Ready 支持精确 Candidate 的批量返工意见”完整 Requirement已转交 [simplify-acceptance-controls](../simplify-acceptance-controls/proposal.md)。本 Change 撤下对应 delta；下文旧设计、任务及验证保留为原阶段记录，不证明意见不阻断、执行生命周期锁或新增来源诊断已经实现。相关后续 coverage 与 Current 推广由新 Change 收口。

> 2026-10-12 Proposed 条款接管：ready-acceptance 的“Ready 来源于精确密封的 Candidate”“Human Accept 明确且可恢复”“Ready 按明确触发提供统一验收资格”“Accept 在目标写入边界重新检查”四个完整 Requirement 及对应改名已转交 allow-accept-after-basis-change，本 Change 撤下对应 delta。下文涉及这些条款的计划与结果保留为原阶段记录，不再构成当前 Proposed 定义，也不能证明新基础变化流程已实现；后续实现、coverage 与 Current 推广由新 Change 收口。本 Change 其他差量与历史证据保持原范围。

## Why

当前正式结果通道已脱离聊天JSON，但产品仍把R证明满足度等同Candidate/Ready资格：Host在无R或材料已有Host/Human来源时跳过独立复核，Core要求所有R有可信材料才密封，并将每R综合结论复制到所有Binding。缺少观察由此被当成自动返工或单条材料失败，代码本身却没有必需的独立通过结论。

环境上下文和结果导航也有可控断点：空服务在Host建立RuntimeBasis前返回，复核上下文退回Project catalog；真实blocker已在ImplementChange保存，聊天却没有该结果真实来源Turn。应分别在runtime owner和结果owner修复，界面只读取同源事实。

## What Changes

Reviewer 对话与正式结果入口已推广到 Current，见 WorkRound Reviewer 推广记录；本 Change 的复核来源、存储和裁决契约保留。

- 保留Change阶段。R只显示未验证、未通过、已通过；无当前适用正式结论才未验证，正式否定含证明不足，理由区分缺观察与实际实现失败。Session表达活动，R不来回重置。
- 扩展唯一sdable_submit_evidence_review：一次完整提交codebase与权威输入全部R，复用 approved/reason 及 verdicts 名称，Codebase/R 均增加 summary，保留可选 binding 定点反馈。Host派生身份，Core完整校验和原子保存；worker不能代报。
- Ready要求worker请求精确材料、独立Codebase通过、无待Human执行blocker和既有材料/Candidate/Gate条件；R未全通过不再否决Ready。无R、无Evidence或全部材料可信仍必须独立审代码。
- 代码否定以completed/continue交还真实requester worker，保持Running；保存/交付失败仍是failed。复用既有ReadyRequest、来源关联、停止与恢复，不新建派发系统。
- Accept由Core capability投影，操作时重查精确basis；持久保存Human接受时呈现的结论与限制，不把R改绿。已知未实现承诺仍须Rework或Human明确Definition修订，Current收口不隐藏边界。
- Ready 的 Accept 资格与禁用原因改为同一结果：进入或重入、相关内部事实变化、点击时查询，删除按钮固定周期全量预检。点击立即占用并等待同一次复检和命令交接；保留 Host 写入检查及既有失败重试，不新增外部 Git 监听或常驻复检按钮。外部清理后重入刷新，新增语义仅为 Proposed，见[交互设计](design.md#2026-10-09-accept-资格与点击闭环)。
- Draft平铺R；Running/Ready使用全部可见、窄屏换行的R Tabs及三态。E Tabs 按证据序号命名，仅列当前适用材料；主文案分别使用 Evidence 与正式结果的 summary，类型/来源使用紧凑枚举标记，长文按需展开。删除当前 admission、R 下“其他与历史材料”和“证明复核”区域；未关联材料归 Change，历史事实由已有记录回读，独立 Capture 路径保留。
- reviewer聊天归档操作附近增加只读可展开正式结果，代码结论与原因优先，含R定位链接和材料适用性；session-line只投影轻量代码tag，worker及各入口读同一回执。
- ImplementChange结果保存真实来源Turn，Ready请求保存实际requesterTurn；创建者来源、Turn结算关联和结果来源不混用。聊天与运行Tab共用attention和Human入口，旧来源未知不猜补。
- 环境改动由[运行配置Change](../clarify-preview-runtime-configuration/proposal.md)拥有：空服务也保存Basis，空图Node不适用，三层事实由同一runtime factory提供；每轮Review保存当时context，动态变化不回填历史。

## Capabilities

### New Capabilities

无。所有变化位于既有复核、Ready、运行环境、会话和展示责任边界。

### Modified Capabilities

- trusted-evidence-candidate-gate：完整代码/R复核、三态、R/E责任、独立代码门禁、作者 summary、当前适用集合及删除当前 admission/确认Evidence。
- ready-acceptance：精确Ready、同源worker反馈、独立R结果、显式Accept依据。
- preview-runtime：Project配置/Attempt选择/当前观察分层与有限自主验证。
- agent-intent-configuration：同一受限review意图覆盖代码及证据，只读材料和独占上报。
- agent-activity-presentation：共享正式 view、代码 tag 与 Session 活动分离；以需求与验收中的代码摘要查看入口承接原 R 下整轮复核入口。
- change-workspace-presentation：R/E Tabs、分层反馈、阅读入口和现场保持。
- managed-execution：Human blocker范围、结果真实来源和现有结算边界。
- agent-conversation-presentation：真实来源Turn导航与共享attention。
- storage-compatibility：已有完整复核、来源和 Accept 依据转换保留其实际登记身份；2026-10-13 新增 summary 与 admission 退役的后续相邻转换义务，具体数字版本在施工时核对登记链确定。历史 layout 计划和修正记录不被本轮改号。

## Impact

A统一拥有公共复核/Ready/结果来源模型、Project迁移、Host门禁与投影；B拥有RuntimeBasis、runtime10→11转换和环境factory；C拥有React/样式/本地化、blocker最近生产关联及聊天消费。共享文件串行交接，具体路径和依赖见[设计](design.md)；后续负责人在自己的隔离worktree中委派有限施工子Agent并亲自验收，不并行修改同一规则。

2026-10-09 先交付 Proposed Spec；2026-10-12 已按确认的 Accept 资格与点击范围施工，使用独立 worktree、6.1-sol 子 Agent 和全新上下文 CR。实施、逐层测试与剩余缺口见[本轮记录](verification-accept-interaction.md)、[待办](tasks.md)及coverage（内部记录未随公开源码发布）。用户明确选择先完成代码与 CR、保留原生待验；因此本轮不推广 Current，保留对应 delta 和推广任务。历史实现和验证仍见[verification.md](verification.md)、[integration.md](integration.md)、[conversation-placement.md](conversation-placement.md)，不得混作新增语义的证明。Git commit 与 init 合并属于 manual-governed 工程边界，不创建 SDable 的 Human Definition、Accept 或发布事实。

## 已推广的展示范围

2026-10-09 已将本轮同步且落地的共享展示条款纳入 Current；已推广 delta 从本 Change 移除，其余内容继续 active。条款、来源与验证边界见 [current-promotion.md](current-promotion.md)；上文原提案和历史验证不因此成为全部完成结论。

## 2026-10-13 阅读契约范围

本轮把已讨论的阅读规则落为 Proposed delta，不修改产品源码、Current、真实数据或运行中的 App。内容包括：

- 一两句、1–160 个 Unicode 字符的 summary；Evidence 由提交者提供，Codebase/R 结论由 reviewer 提供，Agent 仍读取完整材料。
- 当前模型删除 admission 及旧信任/重置/投影路径；source 保留真实来源，Capture 采集与 Evidence 提交各守其身份。
- R 下只呈现当前适用材料；从未绑定的当前材料归 Change，旧绑定不变成未关联材料。
- 删除 R 下冗余历史材料和复核列表，保留代码摘要查看、reviewer 正式结果与 Change 记录，长文默认收起。
- 旧数据显式转换，历史没有作者摘要就显示缺失；历史事实、原件引用、回执与恢复义务保留。

物理清理仅规定引用保护条件；本批不承诺自动回收、不新增清理入口、定时任务或保留期限。代码/需求/复核运行三者状态继续独立。本次 Spec commit 属于外部 manual-governed 工程步骤，不产生 SDable 的 Definition 确认、Ready、Human Accept、Current 推广或发布。

## 2026-10-18 MCP 结果契约衔接

本次 MCP 衔接已推广到 [Current 工具结果](../../specs/agent-tool-access/spec.md)与 [Current 错误报告](../../specs/error-reporting/spec.md)：常规拒绝默认不上报、异常沿既有旁路报告，业务终态与调用结果分别表达。Ready 与 Evidence 分别遵循 [Current Ready](../../specs/ready-acceptance/spec.md)和 [Current Evidence](../../specs/trusted-evidence-candidate-gate/spec.md)。本 Change 的其他差量仍保持原状态，非 MCP 协议不变；旧验证记录不自动证明本轮行为。实际证据、保留失败与未验证范围见本次实施记录。
