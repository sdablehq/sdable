# 统一 Host 任务失败边界

> 2026-10-26 部分推广：本轮执行防御删减已按用户授权进入 Current，范围与证据见收口记录。对应两项 Requirement 不再作为 active delta；本文此前的 Proposed／未推广描述属于当时记录，其余历史提案仍保持 Proposed。

状态：Proposed；施工基线已整合至 `8efc5771c`。B 主体及独立上下文 CR 确认的 5 项问题已修复，复查无新增 finding，44 项定向回归通过；最终工程验证结果已记录，本阶段以工程提交收束并按授权合入。7 Requirement / 19 Scenario 未整体成立；具体结果见 [verification.md](verification.md) 与 [coverage.md](coverage.md)。

目标是让 Host 命令和后台任务的可展开异常持续拥有结果接收者，由原领域 owner 结算并提供本地诊断。Rust 类型约束、静态门禁和运行时恢复分别验证。

## Documents

- [提案与范围](proposal.md)
- [整体设计、成熟方案与 Rust 保证边界](design.md)
- [分批任务](tasks.md)
- [Scenario 验收映射](coverage.md)
- [实际验证记录](verification.md)

## Spec Deltas

- [错误报告：请求异常、领域结算与诊断](specs/error-reporting/spec.md)
- [受管执行：结果所有权与监督故障](specs/managed-execution/spec.md)
- [应用退出：任务收束与异常恢复](specs/application-exit/spec.md)

最终正式 Catalog：Core 747 通过、2 跳过；Host 983/984，唯一失败为未修改的路径 fixture；类型、规模、命令契约、Clippy/编译正反例与前端构建全部通过。Catalog 仍记 failed，Host 失败后的 Core definition 后续步骤未运行。用户已明确本轮合入暂不考虑该非 B fixture 和真实 Agent 未调用 leave 的验收前置失败；两项失败继续保留，不改记 passed，也不扩展修复。

CR 修复后的最终隔离原生验证已通过，194 个审查候选源文件 SHA 与该构建一致；实际 IPC、诊断、独立查询、两次正常退出及同 AppData 重启证据与构建身份已保留。之前的原生通过与失败分别记录。真实 Codex run5 通过，run6/run7 第二会话未调用目标工具而整体失败；run7 已确认工具成功发现，未调用原因仍未确认，停止进一步 Provider 调查。真实 Agent、MockRuntime 与原生 App 各自承担独立证据。

交付使用外部工程工具与指定隔离 worktree；现有修改和 stash 保留。这不代表 SDable Definition 确认、Ready、Human Accept、Current 推广或发布。
