# Tasks

2026-10-13 当前范围：用户已确认进程内锁、Host 崩溃后锁消失及原 Change 原地恢复，并在 Spec 提交后明确恢复实施。实现及独立 CR 已完成；用户审阅三项范围外测试失败和原生/真实 Agent 缺口后，明确允许保留这些限制，提交并与此前改动一起合入 init。Current、Human Accept 与发布仍独立处理。

阶段结果及已解除的自动审批拦截见[恢复实施后的阶段验证](verification-resumed.md)。局部通过不勾选尚未闭环的整项任务。

## 1. 当前 Spec 修订

- [x] 1.1 核对 ready-acceptance、managed-execution Current 和相关 active delta，复用部分效果恢复、既有围栏与原恢复入口。
- [x] 1.2 修改执行互斥完整 Requirement：同一 Host 内实际执行持锁、结束释放、有限执行及停止等待。
- [x] 1.3 明确 Host 整体崩溃后原锁消失、旧身份失效、不自动续跑，并在原 Change 呈现中断与恢复入口。
- [x] 1.4 补齐效果已发生但回执缺失、未知结果保留和原地重试，不盲目重放已完成步骤。
- [x] 1.5 撤下跨进程锁继承、独立守护和自动接管方案，保留历史验证的原始结果和适用范围。
- [x] 1.6 完成严格校验、逐 Scenario 映射、条款保留、active 唯一归属、组合应用与内部链接检查。
- [x] 1.7 审查仅含本次 Spec 文档的 staged diff，并用独立 commit 收束。

## 2. 实施

- [x] 2.1 核对暂停代码与当前 delta 的差异，收敛于现有执行 owner 和 Project 进程内互斥，不保留已取代的跨进程锁或独立守护路径。
- [x] 2.2 Host 存活期间统一成功、普通失败、正常停止、超时和可处理异常的资源收束与释放；失败历史不构成占锁。
- [x] 2.3 重启失效旧执行身份并投影原 Change 的中断现场；原地恢复重新持锁，核对实际结果并继续剩余步骤。
- [x] 2.4 接通同源停止与错误详情，保留迟到请求隔离和最终提交边界；不从 UI 状态推导写权限。
- [x] 2.5 完成意见不阻断 Accept、原 Rework、具体错误来源与 handling_failed 的既有范围，避免平行规则。
- [x] 2.6 核对持久 payload：本次新增字段仅为运行期 DTO，未改变持久格式，无新增存储版本或转换。

实施项完成表示源码与接线完成，不替代下方完整产品验证。Core/Host 及前端已取得的实际结果见阶段验证，未完成层仍保留未勾选。

## 3. 产品验证与治理

- [ ] 3.1 证明执行期间互斥、正常结束释放、停止/超时及同一 Host 内未确认停止的准确限制。
- [ ] 3.2 证明 Host 崩溃后原锁不复活、不自动执行；用户原地恢复可处理部分完成、回执缺失和无法确认的真实结果。
- [ ] 3.3 验证 A 失败不拖住 B、已完成效果不重放、迟到停止/结算不影响新执行。
- [ ] 3.4 验证意见、预检与错误实际 UI；通过既有 Catalog 完成相称 Core/Host/前端检查，保留原始失败。
- [ ] 3.5 原生 App 和真实 Agent 路径分别取证；fixture、编译和文档校验不能替代。
- [x] 3.6 完成独立上下文 CR 和集成前现场、祖先及重叠检查；取得用户保留已列验证限制进行工程提交并合入 init 的明确授权。提交与集成结果以 Git 历史为准，不推断 Current、Human Accept 或发布。

独立上下文 CR 与三项范围外失败的相关性补审均已完成，无 actionable findings。工程收束依据用户的明确允许执行；该允许不把失败改成通过，也不补足 3.1 至 3.5 尚未闭环的完整产品证据。

## 返工意见入口收敛（2026-10-14）

- [x] 按用户确认先更新两个既有 delta 与 coverage，明确返工弹窗为唯一意见编辑/保存入口，并保留已有逐项意见及原 Candidate 归属。
- [x] 删除独立按钮、逐项编辑状态和保存入口，复用现有弹窗草稿及提交链路；不改变 Core/Host 或持久数据。
- [x] 浏览器回归、OpenSpec strict、受影响 Scenario coverage 与旧入口扫描通过；Catalog 前端构建已运行并保留既有 TS2345 失败。用户明确允许保留该失败及原生/真实 Agent 待验，仅对本次文件做工程 commit 收束；准确记录见返工意见入口验证文档。
- [ ] 原生 App 与真实 Agent 路径分别取证；本轮不因浏览器或工程结果自动推广 Current、Human Accept 或发布。

## Current 部分推广

2026-10-14 用户明确要求合并 init 并推广 Current。本次把“Ready 按明确触发提供统一验收资格”完整 Requirement（15 Scenario）及其 rename pair 交由 unify-checks-and-status-lists 一并归档；本 Change 其余 3 Requirement / 27 Scenario 保持 active。此归属调整不增加实现或执行证据。

## 检查清单入口收敛（2026-10-15）

- [x] 核对 Current 与 active 唯一归属，先修订完整诊断条款并补充七项交互 Scenario 和 coverage 计划。
- [x] 严格校验 Spec、保留旧 Scenario，完成组合应用与 coverage 检查后再施工。
- [x] gpt-6.1-sol 子 Agent 删除旧详情按钮/dialog/重复重试入口，复用检查清单与错误复制，实现非模态固定、展开、键盘退出及作用域隔离。
- [x] gpt-6.1-sol 子 Agent 交付最小浏览器回归，验证完整事实、复制成功/失败、失败重试及恢复、无额外查询/Accept、窄屏与键盘。
- [x] 独立上下文 CR 与本轮问题收束完成；主 Agent 审查最终差量，执行同材料 Catalog、Spec、coverage 与旧入口检查。Catalog 为 53 passed / 5 既有 failed，构建四条既有类型错误、全仓 source-size 既有 include! 失败如实保留；详见本轮验证（内部记录未随公开源码发布），不宣称完整门禁通过。
- [ ] 原生 App 与真实 Agent 路径尚未执行；已分别记录环境与证据边界，不将浏览器 fixture 或工程检查冒充产品 Human Accept。
- [x] 用户明确允许保留已列 5 项基线测试失败、4 条构建类型错误、1 处 Host include! 检查失败及原生/真实 Agent 未验证，仅做本轮工程提交。已审查本次 13 个文件的 staged diff；提交结果以 Git 历史为准，不推广 Current、不合并 init、不处理 summary 并发问题。


## 诊断条款部分推广（2026-10-15）

用户在工程提交后明确要求“合并并推广”。本次将“验收检查保留来源与可处理诊断”完整 Requirement / 12 Scenario 原文移入 [ready-acceptance Current](../../specs/ready-acceptance/spec.md)，对应 active delta 已移除；本 Change 剩余返工意见及验收互斥 2 Requirement / 22 Scenario 继续 active。上方 2026-10-14 的 3 Requirement / 27 Scenario 是当时快照，后续新增七项并完成本次移交。

本轮只为七项新增清单交互维护精确 Catalog 绑定；原有五项诊断仍保留生产者及完整路径证据缺口。实现阶段失败和未验证层保持原样，详见 [本次推广与集成记录](promotion-pinned-checklist.md)。Current 文档、Git 合并、原生 App、真实 Agent 和 Human Accept 分别记录。

- [x] 按后续明确授权完成诊断完整 Requirement / 12 Scenario 的 Current 移交，保留其余 2 Requirement / 22 Scenario active；七项精确 Catalog 维护、集成回归及独立 CR 已完成，原始失败与证据缺口保留。主 Agent 审查 staged diff 后收束集成提交，init 最终快进身份以 Git 记录为准。
