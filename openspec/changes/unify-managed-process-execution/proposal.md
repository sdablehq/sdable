## Why

SDable 的 Git、OpenSpec、Agent、Preview、安装与系统工具分别管理外部进程，混用同步等待、后台线程、局部超时和独立输出收集。部分调用虽声明 deadline，却未在实际进程等待中落实；部分阶段在外部工作结束后才写入 Projection。既有退出协调已落地，但仍把未激活 Project 与无关探测资源合并为拒绝条件，空闲资源的中断确认和宽限期后自动强杀也不符合拟议关闭语义。

需要全量统一第一方运行时的外部执行托管，并为 Agent 与其他执行提供同一个正常关闭入口。进程执行事实归执行器，业务结论仍归现有领域。

## What Changes

- **BREAKING**：替换分散的进程启动、等待、取消、超时、输出收集和回收路径；最终只允许共享执行边界及有明确合约的平台适配器持有这些能力。
- 采用 Host 进程内异步监督，为短命令、有限任务和长期协议进程提供有界调度、所属身份、日志、终态与恢复回执。
- 保留 Human 选择的可执行程序、Node 基础、Service 和 Gate 命令语义；替换执行机制不授权变更命令内容、凭据或项目配置。
- 复用领域 Store、ActionExecution 和 Projection；进程退出码不直接决定 Turn、Service readiness、Gate、Ready 或 Accept。
- 应用级退出先审查活动工作，Human 同意中断后通知现有所有者、等待与回收；只有空闲资源时直接正常关闭。正常关闭后仍有资源时提供继续、返回应用与明确强制退出选择。
- 正常宽限结束仍有资源时显示通知；真实操作或保存错误保留诊断。只有 Human 明确强制退出后才升级终止已证明归属的残留并结束应用。
- 正常关闭策略先于取消与资源释放生效；错误回调、deadline、Turn/lease 结束、Future 丢弃和 Drop 均服从同一 owner，不能暗中强杀或遗失所有权。独立 owner 先收到通知，再各自有界等待。
- 崩溃后的结果未知不能解释为未执行，不自动重放业务命令。

## Capabilities

### New Capabilities

- `managed-process-execution`：外部进程统一托管、调度、取消、输出反馈、终态与恢复边界。

### Modified Capabilities

- `application-exit`：既有能力的正常/强制退出差量，涵盖准入、跨领域停止、实际资源通知、全部释放入口的一致关闭策略与失败恢复。已成立要求以完整 MODIFIED/RENAMED delta 调整，新的共享约束以 ADDED Requirement 表达；不复制或改写 active reliability-kernel 中的 Turn/Change 生命周期。

## Impact

- 影响 Core 的外部执行依赖、Desktop Host、Agent transport、Preview Provider、应用启动/退出入口、前端应用级弹窗与 Projection 订阅。完整调用族见 [migration-inventory.md](migration-inventory.md)。
- 2026-09-30 用户已要求按照现有退出所有者的最小关闭方案实施。责任、顺序和批次见 [orderly-exit-plan.md](orderly-exit-plan.md)，实际证据见 [validation.md](validation.md)。全量执行器迁移仍是后续工作；没有 Current 推广或生命周期迁移。
- 仍处于外部工具辅助的工程准备边界；文档 commit 不代表 Human Definition 确认、Human Accept、集成或发布。
- 不引入独立守护进程、分布式队列、自动业务重试、第二套业务任务库或开发工具链对桌面运行时的依赖。

## Current 收口边界（2026-09-26）

本 Change 中 init 已实现部分已经由 `archive/2026-09-26-promote-landed-init-specs` 推广 Current。当前 specs 仅保留相对 Current 的未来差量；完整原始版本可从 init `c29425e68` 追溯。历史 tasks/coverage 的未执行项不改写为通过。

## Change 专属连接的后续细化（2026-10-16）

harden-resource-closure-and-nested-progress 已推广 Current，在本 Change 的正常 / 明确强制关闭 owner 规则上，细化同一 ACP 连接的幂等收尾、Provider 能力协商、剩余责任诊断及公共子进度。本 Change 继续拥有应用退出和进程托管基础合约；新包不要求全量统一资源状态机，不把观察超时变成自动 SIGKILL，不将局部修复视为本 Change 全量迁移完成。

## 生命周期协调接口细化（2026-10-25）

本轮仅提出 [owner 生命周期接口方案](owner-lifecycle-plan.md)：复用 ExitCoordinator、TaskSupervisor 和实际资源 owner，将停止请求与收束观察分开，统一关闭报告并消除退出汇总与进度中的重复解释。在既有 application-exit delta 中补充 E47–E49；全量进程迁移及历史未验收项保持原边界。运行时施工尚未开始，方案检查与历史实现证据分别记录。
