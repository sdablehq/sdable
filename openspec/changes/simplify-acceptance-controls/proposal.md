# 审阅意见、验收执行占用与失败诊断

状态：Proposed。2026-10-12 用户确认进程内执行锁与崩溃后原地恢复，Spec 已独立提交；随后明确恢复实施、产品验证与独立 CR。2026-10-13 用户审阅最终结果后，允许保留[验证记录](verification-resumed.md)中的三项范围外失败和原生/真实 Agent 缺口，提交并与此前改动一起合入 init。历史阶段结果保留，Current、Human Accept 与发布不由工程提交或合并推断。

## Why

审阅意见曾被当作 Accept 拒绝条件，未完成回执曾在实际执行结束后继续阻断整个 Project，部分检查又丢失具体错误来源。本次将意见、活动执行占用与恢复记录分别交回既有责任边界。

锁只服务当前 Host 中的一次实际执行。Host 崩溃后的产品承诺是保留中断现场、由 Human 明确恢复原 Change，并按实际结果继续；不要求跨进程保锁或自动接管旧执行。

## What Changes

1. 编辑中或已保存但未提交 Rework 的意见均不单独阻断 Accept；保存记录保留 Candidate 归属，明确提交 Rework 才触发返工。
2. 实际 Accept／恢复开始前取得 Project 进程内互斥锁，执行结束后释放。Host 存活期间保持有限执行和停止等待，进度区域可停止本次执行；失败与未开始步骤不继续占锁。
3. Host 整体崩溃或被终止后，锁随进程消失。重启不恢复历史活动锁、不自动续跑；原 Change 展示中断现场并可原地重试。恢复核对真实结果，已完成不重放，无法确认则保留现场与具体诊断。
4. 条件不满足与检查执行失败分开；Human 可读取原来源、步骤、路径与命令诊断、OpenSpec issues 及次生处理失败，并沿既有入口重试。

目标推进后的提示、Git 机械检查和明确“仍然验收”沿用既有 Proposed 合约。Host 仍存活时，停止等待到期不能冒充已停止；Host 整体退出后使用上述中断恢复边界。

## Capabilities

### Modified Capabilities

- ready-acceptance：接管批量返工意见、统一验收资格两个完整 Requirement 及资格改名；增加进程内执行互斥、有界等待、崩溃后原地恢复与来源诊断。
- managed-execution 的 Effect 围栏、迟到结算拒绝与显式恢复继续复用，本次不改变 Agent 写权限或新增通用执行框架。

## Related Changes

| Current / active Change | 本次归属 |
| --- | --- |
| [ready-acceptance Current](../../specs/ready-acceptance/spec.md) | Current 不变；复用 Human Accept 的部分效果恢复与原 Change 恢复入口 |
| [align-evidence-review-contract](../align-evidence-review-contract/proposal.md) | 批量返工意见的完整 Proposed Requirement 已转交本 Change；保存、Candidate 绑定、可选意见返工及既有 Scenario 保留 |
| allow-accept-after-basis-change | 统一验收资格完整 Requirement 与改名已转交本 Change；基础变化、Human Accept、真实合并、写入复检及其他恢复条款仍归原 Change |
| [managed-execution Current](../../specs/managed-execution/spec.md) | 复用 Effect 围栏、中断后显式恢复与 Host 存活时的真实停止结算 |

本分支中旧 delta 已撤下被接管条款；旧设计与验证保留其阶段含义，不证明本轮模型已经实现。实施在隔离工作区整合，最终合入前重新审查 init 现场与重叠。

## Impact

沿 Core 既有身份与回执、Host 执行 owner、原地恢复、统一预检和 UI 错误投影收敛。不新增锁数据库、心跳续租、跨进程锁继承、独立守护进程、自动接管或平行错误系统。Agent 不维护锁或填写 Host 可推导的诊断。

交付包括 [设计](design.md)、[delta](specs/ready-acceptance/spec.md)、[任务](tasks.md)、[Scenario 计划](coverage.md) 与 [本轮文档验证](verification-process-lock.md)。[首轮 Spec 验证](verification.md) 和 [历史实现结果](verification-implementation.md) 不作为新模型通过证据。

## Current 部分推广

2026-10-14 用户明确要求合并 init 并推广 Current。本次把“Ready 按明确触发提供统一验收资格”完整 Requirement（15 Scenario）及其 rename pair 交由 unify-checks-and-status-lists 一并归档；本 Change 其余 3 Requirement / 27 Scenario 保持 active。此归属调整不增加实现或执行证据。

## 检查清单入口收敛（2026-10-15）

本轮按用户明确授权先修订 Spec，再由 gpt-6.1-sol 子 Agent 实施、独立上下文 CR、主 Agent 工程验收。扩展本 Change 唯一拥有的“验收检查保留来源与可处理诊断”：删除常驻详情按钮与独立 dialog，把完整诊断、复制和失败重试放入可固定、逐项展开的就近检查清单。复用 Current 的统一资格读取、完整报告、点击复检与作用域隔离，不改变业务资格、Core/Host、持久格式或基础变化确认。summary 与历史复核摘要兼容问题由其他上下文处理，不在本轮范围。

[本轮设计与验证计划](pinned-checklist.md) 和 [coverage](coverage.md) 先于施工成立为 Proposed；源码、测试和工程验收不能自动推广 Current 或推断 Human Accept。


## 诊断条款部分推广（2026-10-15）

用户在工程提交后明确要求“合并并推广”。本次将“验收检查保留来源与可处理诊断”完整 Requirement / 12 Scenario 原文移入 [ready-acceptance Current](../../specs/ready-acceptance/spec.md)，对应 active delta 已移除；本 Change 剩余返工意见及验收互斥 2 Requirement / 22 Scenario 继续 active。上方 2026-10-14 的 3 Requirement / 27 Scenario 是当时快照，后续新增七项并完成本次移交。

本轮只为七项新增清单交互维护精确 Catalog 绑定；原有五项诊断仍保留生产者及完整路径证据缺口。实现阶段失败和未验证层保持原样，详见 [本次推广与集成记录](promotion-pinned-checklist.md)。Current 文档、Git 合并、原生 App、真实 Agent 和 Human Accept 分别记录。
