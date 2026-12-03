# 统一 Host 任务失败边界

> 2026-10-26 部分推广：本轮执行防御删减已按用户授权进入 Current，范围与证据见收口记录。对应两项 Requirement 不再作为 active delta；本文此前的 Proposed／未推广描述属于当时记录，其余历史提案仍保持 Proposed。

## 2026-10-26 当前修订

本轮已授权删除通用两阶段任务、监督故障准入锁、重复 panic 捕获和回执 Drop 补写；不新增防回归机制。旧阶段关于这些机制的任务与证据仅作历史记录，不构成继续保留要求。当前有效范围见 [design.md](design.md) 首节和更新后的 delta；实际结果见 [verification.md](verification.md)。Current 未推广，Human Accept 与发布未发生。


状态：Proposed；规范提交 81e567067 后，用户已授权在独立 worktree 实施 B。Spec 校验不等于行为通过、Ready、Human Accept、Current 推广或发布。

## Why

已确认的故障链中，异步命令内部发生可展开 panic，业务 Future 未返回 Result，Tauri 的异步响应任务未完成回复；界面因仍在等待而无法结束操作。项目中还存在先返回开始回执、随后继续执行的后台任务，命令层捕获不能覆盖这些工作的后续失败。现有析构兜底能够记录部分缺少终态的情况，但不能保留原始 panic 或证明资源已经收束。

共同原因是执行边界没有持续承担“接收结果并交给原 owner”的责任。B 在正确的责任边界补齐这份合约；A 的同步／异步执行边界修复继续独立负责消除运行时重入等触发条件。

## What Changes

- 统一第一方原生命令与 Agent 工具的可展开异常边界，覆盖实际 Future 执行及 Host 响应投影；成功与已有结构化失败保持原语义。
- 已接纳后台 Future、阻塞工作与独立线程从启动前即有持续结果接收者。调用方离开不丢失 Host 持有的结果、回执与资源责任。
- 由原 Action、Turn、Service 和进程 owner 结算异常、核查已提交事实并执行适用清理；保留主错误、发生身份及 handling_failed。
- 为打包应用提供不依赖 stderr 的本地可读异常诊断，并将监督能力自身的故障接入既有 App 生命周期。
- 退出和重启复用现有准入、领域收束及实际资源核查；不从 panic、等待结束或日志缺失推断业务未执行、资源已停止或可自动重放。
- 将 Rust 类型与可见性约束、Clippy 及命令注册检查纳入实施计划。编译器可保证的接口性质与运行时才可验证的结果接收明确分开。

## Capabilities

### New Capabilities

无。扩展现有执行、错误与应用生命周期能力；不新增 Agent 可见任务模型或独立业务任务库。

### Modified Capabilities

- `error-reporting`：新增请求异常回复、领域异常结算及本地诊断要求。
- `managed-execution`：新增已接纳任务的持续结果所有权，以及监督失效的应用生命周期归属。
- `application-exit`：新增任务结果收束与异常任务恢复约束，不改变现有正常／强制退出的 Human 决策语义。

## Impact

可能涉及 `response`、MCP bridge、Host 任务执行适配、`TypedActionDispatch`、各领域后台任务、退出与启动协调、诊断读取及对应消费界面。实施前按 [design.md](design.md) 的有限调用族清单核对实际 owner，再确定文件分配；仅出现 spawn 或 Drop 不是缺陷证明。

- 本 Change 与 A 共用执行适配和静态门禁，实施时由一个 owner 维护共享接口与配置，不产生第二套 runtime。
- 与 [complete-structured-error-propagation](../complete-structured-error-propagation/proposal.md)、[preserve-error-occurrence-identity](../preserve-error-occurrence-identity/proposal.md) 组合，继续使用已有错误模型。
- 与 [unify-managed-process-execution](../unify-managed-process-execution/proposal.md)、[encapsulate-tilt-supervision](../encapsulate-tilt-supervision/proposal.md)、[complete-attempt-runtime-lifecycle](../complete-attempt-runtime-lifecycle/proposal.md) 保持进程、Preview 和 Attempt 的原所有权；B 不另行定义它们的停止顺序或业务恢复。
- 当前 `application-exit` 与 active 进程 Change 已有退出交互差量。B 只增加与结果接收有关的合约，不复制或裁决首轮确认、强制退出选择等既有差异。
- 当前交付通过外部工程工具完成，没有创建 SDable 业务 Change、推断 Definition 确认或操作原故障业务执行。

## Non-Goals

- 不实施 A，不替代正常 Result 错误处理，不全面禁用 panic。
- 不新增通用调度器、持久任务队列、守护进程、第二套任务页面或自动业务重试。
- 不承诺任意死锁、无让出死循环、OOM、进程 abort、强杀或第三方内部异常都能在原请求内恢复；这些限制见设计。
- 不改写历史回执、未知来源或已有存储版本，不创建本 Change 不需要的存储迁移。
- 本次不推广 Current、不执行 Human Accept 或发布；工程 commit 与合入按 2026-10-08 后续授权收束，不替代这些治理状态。

## Verification

新增 7 个 Requirement、19 个 Scenario，均有 [coverage.md](coverage.md) 中的计划验证。静态门禁另列为工程检查，不伪装成产品 Scenario。当前实际检查及未验证范围见 [verification.md](verification.md)，后续施工顺序见 [tasks.md](tasks.md)。

## 2026-10-18 MCP 结果契约衔接

本次 MCP 衔接已推广到 [Current 工具结果](../../specs/agent-tool-access/spec.md)与 [Current 错误报告](../../specs/error-reporting/spec.md)：常规拒绝默认不上报、异常沿既有旁路报告，业务终态与调用结果分别表达。Ready 与 Evidence 分别遵循 [Current Ready](../../specs/ready-acceptance/spec.md)和 [Current Evidence](../../specs/trusted-evidence-candidate-gate/spec.md)。本 Change 的其他差量仍保持原状态，非 MCP 协议不变；旧验证记录不自动证明本轮行为。实际证据、保留失败与未验证范围见本次实施记录。
