> 2026-10-17 后续局部 Current 推广：仅本次验收顺序与子步骤摘要的两个完整 Requirement／10 个 Scenario 已移交 Current；执行内容五个 Scenario 暂缓推广；其余差量继续 active，历史日期记录与验证缺口不改写。准确范围与 Catalog／集成证据见 [promotion-stability.md](promotion-stability.md)。

# 让受管执行成为进度的唯一来源

状态：Proposed。2026-10-13 已授权按本方案实施，由 gpt-6.1-sol 施工、主上下文协调，完成后由独立上下文复核。实现与验证结果按任务和证据记录；受管执行与验收读取的 Current 尚未推广；2026-10-16 后续验收摘要展示片段已单独收口，见下文。文档与 Git commit 不构成 Human Definition 确认、Human Accept 或发布。

## Why

当前 Accept 只有一条业务调用链，却有两处独立推进进度：外层 `TypedActionDispatch` 按注册表写入 `preflight → integrate`，内层验收执行按实际效果维护 `AcceptProgress`。外层在调用验收实现前已切换到 integrate，弹窗因而无法呈现实际检查、归档、提交、快进、清理和会话关闭。命令成功返回后，独立读取失败还可能把已确认的成功呈现为失败。

根因是普通业务调用方可以直接修改进度状态，步骤定义、实际执行与展示之间没有强制的同源关系。要求开发者手动同步两份状态不足以形成制度保障。

## What Changes

1. 已登记受跟踪操作使用所属 owner 的同一份步骤定义和实际执行计划；步骤的执行、结果结算和进度生成通过受管入口绑定。普通调用方不再直接宣布步骤开始、完成或整个操作成功。
2. 将执行实现与进度写入口收在所属模块内部，复用既有任务监督、效果回执、原子提交及结构化错误；通用 Action 只承载操作身份与同源投影，不另维护领域步骤状态机。
3. 命令结果、事件、快照和界面消费同一组权威事实。发布或刷新失败不得改写已提交结果；响应未知时按原身份回读，不自动重发业务命令。
4. Accept 首先贯通实际检查、现有五个效果步骤和最终 Done 结算。弹窗与详情展示同源步骤、结果、失败及既有停止／恢复入口；正在执行或已结束时，读取不重新执行首次验收资格检查。
5. 以编译可见性、执行边界门禁和实际成功／失败／恢复测试约束接入。迁移覆盖既有操作注册表后，才可宣称全局保障完成；仅增加公共 helper 或修好 Accept 不构成全部完成。

## Capabilities

### Modified Capabilities

- `managed-execution`：增加受管步骤的唯一来源、所属执行边界结算和同源结果消费三个 Requirement。
- `ready-acceptance`：增加真实验收进度贯通和按执行阶段读取两个 Requirement。

全部使用 ADDED delta，不改写已有 Requirement，不把拟议规则提前放入 Current。

## Related Changes

| 既有权威或 active Change | 本次关系 |
| --- | --- |
| [managed-execution Current](../../specs/managed-execution/spec.md) | 复用 Action 操作记录、Change Runtime、启动依赖计划、单存储提交后发布及显式恢复；增加步骤生成与消费约束 |
| [ready-acceptance Current](../../specs/ready-acceptance/spec.md) | 复用明确 Human Accept、效果回执、部分失败恢复与 Ready → Done 最终结算 |
| [preview-runtime Current](../../specs/preview-runtime/spec.md) | 保留启停受理语义、同身份 revision 合并、共享对话框与实际 readiness；迁移现有生产者，不另定 Preview 生命周期 |
| [simplify-acceptance-controls](../simplify-acceptance-controls/proposal.md) | 继续拥有统一资格、实际执行占锁、有界停止和崩溃后显式恢复；本次只约束这些事实如何形成进度及如何读取 |
| allow-accept-after-basis-change | 保留隔离材料准备、Human 明确“仍然验收”、原 Candidate 与最终材料的关联；准备成功不成为验收成功 |
| [supervise-host-task-failures](../supervise-host-task-failures/proposal.md) | 复用已接纳任务的结果接收责任和异常投影，不创建第二监督器 |
| enforce-host-execution-boundaries（已推广归档） | 复用已推广 Current 的 owner 私有实现与显式执行边界；归档保留原编译门禁及验证范围，不改变同步／异步边界 |
| [unify-managed-process-execution](../unify-managed-process-execution/proposal.md) | 进程事实仍由所属进程 owner 产生，进程退出码不直接决定领域成功 |
| [align-evidence-review-contract](../align-evidence-review-contract/proposal.md) | 保留 Done 需求与验收不重复展示完成进度、通过记录页签读取历史的既有边界；统一来源不恢复被删除的 Done 面板 |
| [storage-compatibility Current](../../specs/storage-compatibility/spec.md) | 改变持久结构或语义时按真实来源登记所属版本和转换，保留历史审计含义；具体转换与验证随实施记录 |

本 Change 不接管上表 active delta 的既有条款。其新 Requirement 名称和 Scenario 归属唯一，相关已有规则组合使用。

## Impact

作用范围为既有 `ActionDefinition` 登记的受跟踪操作及其已存在的领域进度，具体清单和批次见 [design.md](design.md)。新接入的受跟踪操作同样受约束。展示类别 `none / inline / dialog` 保持，不为每个内部函数新增产品步骤，也不将 Provider 流式内容、日志或百分比改造成业务终态权威。

业务成功条件、Human 权限、锁和资源 owner、重试授权及效果恢复算法保持原所属边界。先关闭重复进度写入口，再迁移消费者；不保留旧手工阶段作为运行期回退。历史回执仍按已登记来源读取，不补造历史五步或虚构执行时间。

本轮交付既有 13 项登记操作的受管接入、Accept 同源进度消费者、Project layout 10→11 转换及验证接线；独立 CR 发现的 5 项问题已修复并复核闭环。用户取消后续 Catalog，工程提交依据独立 CR 与已完成的定向验证收束。完整检查、原生 App、真实 Agent 和 Current 推广的未完成边界见 [任务](tasks.md)、[Scenario coverage](coverage.md) 与验证记录（内部记录未随公开源码发布）。

## 2026-10-16 验收摘要展示片段推广

依据 Human 指令“合并并推广”，将后续补充的「详情以验收摘要打开同源进度」完整 Requirement 与五个 Scenario 推广到 [change-workspace-presentation Current](../../specs/change-workspace-presentation/spec.md#requirement-验收摘要投影当次执行状态)，删除本 Change 中对应展示 delta。它只收口三态摘要、同源详情入口、按需分隔线、Done 结果阅读和作用域隔离；既有 Current Scenario 全文保留。

managed-execution 与 ready-acceptance 的五个 Requirement 继续保持 Proposed，本 Change 不整体归档。Catalog 精确绑定、集成验证和原生／真实 Agent 等独立限制见 [验收摘要验证记录](verification-summary.md)。

## 后续子进度差量（2026-10-16）

harden-resource-closure-and-nested-progress 已推广 Current，在本 Change 的同源执行基础上增加可选父子步骤、共同子步骤执行接入与共享层级 UI。本 Change 继续拥有受管执行和结果消费的基础 Requirement；新包拥有层级、连接幂等关闭及目录删除前的依赖补强。Accept 进度按所属领域计划投影，新计划的关闭 / 删除顺序与旧回执恢复见 ready-acceptance Current 及该包归档差量；本文件原有实施和验证结果仅证明当时范围，不构成新增子进度已完成的证据。
