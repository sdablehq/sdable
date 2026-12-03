> 2026-10-17 后续局部 Current 推广：仅本次验收顺序与子步骤摘要的两个完整 Requirement／10 个 Scenario 已移交 Current；执行内容五个 Scenario 暂缓推广；其余差量继续 active，历史日期记录与验证缺口不改写。准确范围与 Catalog／集成证据见 [promotion-stability.md](promotion-stability.md)。

# Tasks

状态：2026-10-13 代码施工与独立 CR 复核完成，按用户最新指示提交收束。共享 Core／Host 接口、前端消费者和验证接线由 gpt-6.1-sol 施工，主上下文协调；独立 CR 发现的 5 项问题均已修复并复核闭环。用户明确取消后续 Catalog，未执行的原生 App／真实 Agent 和完整基础检查保留证据限制，不标成通过。受管执行与验收读取的 Current 尚未推广；2026-10-16 后续验收摘要展示片段单独收口，见末节。

## 1. Spec 与审查材料

- [x] 1.1 核对 Current、相关 active Change、真实调用链与两份进度的写入位置，形成有边界问题清单。
- [x] 1.2 新增共享受管进度和验收投影 delta，明确唯一来源、结算、读取与失败／恢复语义。
- [x] 1.3 明确现有能力复用、成熟方案约束、13 个已登记操作的有限迁移批次及历史数据边界。
- [x] 1.4 为每个新增 Scenario 编写计划覆盖，区分编译门禁、实现测试、原生 App 与真实 Agent 证据。
- [x] 1.5 完成严格 OpenSpec 校验、逐 Scenario 映射、内部链接、Current／active 归属与组合一致性审查。
- [x] 1.6 完成仅含本 Change 文档的 staged diff 审查；工程收束以包含本任务单的独立 commit 为准。

## 2. 共享受管接入合约

- [x] 2.1 在现有 Action／control_plane 边界收敛受管入口、单一步骤定义和领域结果交接，明确共享接口的单一维护责任。
- [x] 2.2 先移除被替换的普通调用方状态 setter 和可绕过执行入口，再接入组合执行；保留领域真实成功条件、持续执行交接及依赖语义。
- [x] 2.3 复用领域回执、提交后发布和结构化错误，明确 Action 派生／物化投影的单一来源，禁止跨 Store 独立双写结算。
- [x] 2.4 确认持久表示及来源；若 payload 结构或语义变化，登记所属版本与逐段转换，并证明原子提交、失败保留与重启回读。
- [ ] 2.5 在既有 Catalog 接入编译正反例和实际符号门禁；证明外部调用方不能访问私有执行实现或进度写能力，避免源码字节／调用写法冻结。

## 3. 批次 A：Accept 纵向闭环

- [x] 3.1 删除外层 preflight／integrate 的独立阶段定义及推进，普通、准备后接受和原地恢复使用同源步骤投影。
- [x] 3.2 真正的 Accept 弹窗展示检查、现有五步输出、最终结算及原停止／恢复入口；Ready 详情与记录复用同一来源，保留 Done 需求与验收不展示进度。
- [x] 3.3 按当前执行阶段读取资格或结果；淘汰跨阶段旧请求，保留当前真实诊断。
- [x] 3.4 消费成功命令返回，分开刷新失败与业务失败，按原身份处理未知结果；首次即终态仍可展示。
- [ ] 3.5 验证正常完成、部分失败、结果提交失败、停止未确认、中断恢复、迟到响应与终态工作区清理；原 Git 恢复算法不因进度统一被重写。

## 4. 批次 B／C／D：其余已登记操作

- [x] 4.1 迁移 ApproveAndRun、ResumeChange、StartPreview、StopPreview；保持动态依赖、readiness、受理和最终结果的区别。
- [x] 4.2 迁移 DefineChange、ImplementChange、VerifyCandidate、AgentTurn；保持真实 Turn／目标结果交接、Human 输入和持续执行成功边界。
- [x] 4.3 迁移 PreviewCapture、IntegratePreview、AdmitEvidence、StopAll；保留所属捕获、集成、Evidence 和资源停止事实。
- [x] 4.4 重新枚举当前登记项，检查每项受管生产者、结果接收者、展示消费者和历史读取；删除所有被替换的可达旧推进路径，不保留兼容执行或 fallback。
- [ ] 4.5 用各批次生产边界的最小成功／失败／恢复用例验证，按事实报告尚未迁移范围；不得以 Accept 单点完成勾选全局保障。

## 5. 产品验证与治理收口

- [ ] 5.1 通过同一材料上的编译门禁、最小 Scenario 实现测试与消费者契约；基础 Core／Host／前端检查按既有 Catalog 执行，保留原始失败。
- [ ] 5.2 原生 App 观察实际 Accept 弹窗的完整进度、快速终态、读取失败、停止和恢复；浏览器 fixture 不代替原生证明。
- [ ] 5.3 真实 Agent 通过既有可用工具发起并读取已登记操作，证明无需重复维护可推导身份；Agent 不能执行 Human Accept。Accept 的 Human 入口单独记录。
- [ ] 5.4 完成历史数据与中断来源回读、必要迁移、旧路径零残留和所有登记项覆盖核对；记录证据范围与未验证限制。
- [x] 5.5 在实现与相称验证完成后，由未参与施工的独立上下文 CR 复核；归集并处理本次改动引入的问题，复验后保留审查结果。
- [ ] 5.6 复核相关 Current／active delta 没有冲突，在完整成立后按规则推广 Current、保留全部存续 Scenario 并归档本 delta；工程 commit 不代替这些状态。

## 本轮收束边界

- 2.5：生产符号门禁与正反例已接线；完整门禁没有取得通过结果。Host lint 的 125 项既有 runtime owner 命中保留，按用户要求不修复；本次新增的相关命中已处理。
- 3.5／4.5／5.4：已完成邻近存储转换、持久失败／恢复、真实 owner 结算与消费者的定向验证；未声称 13 项端到端均实际运行。最后一批 Host 17/17、前端消费者 41/41，详见 verification.md。
- 5.1／5.2／5.3：用户明确表示 Catalog 尚不完备，本轮不再进行；完整 Catalog、原生 App 和真实 Agent 未执行完成，不能据此宣称通过。
- 5.6：保留 Proposed delta 和已有 Current，工程提交不代替 Current 推广、Human Accept、合并或发布。

## 2026-10-16 验收摘要与按需分区

- [x] 将页面平铺进度替换为三态摘要、同源详情与随摘要显隐的分隔线，先补 delta 和 coverage。
- [x] 实现摘要、精确身份重开现有验收弹窗，保留停止／恢复／结果重读和 Done 边界。
- [x] 执行相称 OpenSpec、Scenario coverage、浏览器回归与前端基础检查，记录原生和真实 Agent 的独立限制；13 项直接相关浏览器用例与前端构建通过，整组 3 项既有失败保留，见 [verification-summary.md](verification-summary.md)。
- [x] 审查 staged diff 并以包含本任务单的独立 commit 收束；不据工程提交推断 Current、合并或 Human Accept。

## 2026-10-16 验收摘要 Current 推广与合并

- [x] 核对 `init`、来源 commit、全部工作树、未提交文件与祖先关系；复用已有隔离工作树，目标无新增提交且无脏文件重叠。
- [x] 将验收摘要完整 Requirement 与五个 Scenario 移入 Current，保留既有 Scenario，移除对应 active delta；其余 Proposed 不推广。
- [x] 通过既有 reviewScenarioBasis 与 saveCatalog 更新五项精确 Catalog binding／basis；1843 个原有 Scenario 与 1853 条既有 Catalog 投影均未变，新增五项无 missing/stale。
- [x] 完成集成验证和 staged diff 审查，以包含本任务单的 commit 收束推广；提交后仅在目标仍为核验基线且干净时执行 `--ff-only` 合并 `init`。

## 2026-10-17 验收顺序与稳定子步骤摘要

- [x] 核对基线与领域／共享展示 owner，先补 delta 和逐 Scenario 计划覆盖。
- [x] 验收领域收敛新计划顺序和稳定依赖；保留历史原序与已完成效果，普通与 prepared 入口一致。
- [x] 共享摘要固定一行，问题持续可见，主动展开和稳定阅读身份；覆盖 Accept 与 Preview 消费者。
- [x] 执行 OpenSpec、Scenario coverage、定向 Core／Host 与前端、浏览器验证并如实记录；Host 测试因基线编译错误未实际执行，Core 18/19 原始失败保留，详见 verification-stability.md。
- [x] 独立上下文 CR 与主 Agent 有边界验收完成；本次由主 Agent 审查 staged diff 并以边界清晰 commit 工程收束，不代表 Current、Human Accept、合并或发布。

## 2026-10-17 局部 Current 推广

- [x] 仅移交本次指定完整 Requirement，保留其余 active 与未修改 Current，并明确当前规范落点。
- [x] 通过既有 reviewScenarioBasis／saveCatalog CAS 完成新10项精确关联，保留无关basis；核对严格Spec、字节、链接与静态映射。
- [x] 记录 Catalog 0/1未执行的材料限制与原entry consumer 22/22通过；既有实现证据及基线／原生／真实Agent缺口保留。
- [x] 独立CR最终复核与root内容验收完成；三项实质问题归集收束，无剩余阻塞本次两个Requirement推广的问题。
- 后续执行说明：由root审查staged diff、promotion commit、复查init并仅在适用时ff-only，以实际Git结果为准；本检查点不将尚未发生操作标为完成，不代表产品Human Accept或发布。

## 原 Action 范围内的长操作观察

- [x] 收敛已提交进度发布和按原身份回读，保留已有领域恢复与历史记录。
- [x] 量化首条进度及稳态发布的读取变化，运行定向验证并完成独立复核。
