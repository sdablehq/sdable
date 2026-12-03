# 2026-10-04：审批与上下文观察冲突整合

本轮仅将 `init` 的 `7d43556897e9de375753ad8b5092d42c5d5c81fb` 合入 feature 分支 `codex/context-maintenance-visibility`，其整合前提交为 `7e3d87826580821e84a97591ebfa6d291174ee8c`。不更新 `init`、推广 Current、执行 Human Accept 或发布 App。

## 冲突原因与处理

三方合并发现三处冲突；原因是审批与上下文观察在相同入口增加了不同职责，而非两种行为互相替代：

| 文件 | 保留的职责 |
| --- | --- |
| `providers/mod.rs` | 同时保留权限请求校验与按 prompt 协商的 Turn observation hooks |
| `providers/codex.rs` | 保留原生权限模式/metadata 校验，以及上下文观察能力声明和建立 |
| `acp_host.rs` | prompt 退出时保留所属权限等待的取消与错误收集，同时保留临时提示清理；原主错误与 `handling_failed` 语义保持 |

双方已有的取消路径、协议 reader、Session 关联及 UI 投影均保留。没有新增产品状态、扩展协议或持久格式。复用 [上下文准备 delta](specs/agent-activity-presentation/spec.md) 与 [审批 delta](../align-codex-approval-boundary/specs/agent-connection/spec.md)。

两侧独有文件逐项比较：feature 55 个、init 90 个均与其父提交一致；10 个无冲突的共有文件与自动合并结果一致。3 个手动冲突文件单独审查。其余差异仅为下面两个测试文件、本记录和 coverage 入口链接。审查详情保存在本地 `.test-results/context-integration-preservation.json`。

## 联合 Scenario 验证

现有 `context_preparation_crosses_stdio_and_clears_at_native_and_transport_boundaries` 增加四个权限交错分支，没有另建运行时实现：

| 场景 | 同一 stdio Host 中的断言 |
| --- | --- |
| 权限尚未回答时收到准备信号 | reader 继续转发上下文提示和普通工具；选中原 optionId 后正常完成 |
| Turn 正常结束但权限仍未回答 | 权限 owner 只取消一次，提示清除，迟到批准被拒绝 |
| 等待权限时取消 Turn | 使用取消语义收束，两组状态均清理，迟到批准被拒绝 |
| 提交未提供的 optionId | 原权限错误传播到 Turn，权限等待和上下文提示同时清理 |

这些分支对应“权限等待不阻塞传输且由执行生命周期收束”“选项不存在或协议结构无效”和“准备提示只属于当前活动 Turn”。成功、失败及取消共同验证两边的收尾逻辑没有被择一覆盖；恢复语义继续由既有 Agent Runtime 用例覆盖。

合成后的审批提示增加只读查询依赖，`agent-turn-status.spec.ts` 的桌面 fixture 因缺少四个 exports 首轮构建失败。补齐空审批列表、桌面可用性、projection revision 和 collection 的只读 mock；原有状态、串流和 Session 隔离断言未删除或放宽。

## 已执行结果

| 检查 | 结果与记录 |
| --- | --- |
| 上下文定向 Rust | 20 passed / 3 ignored；`.test-results/context-integration-rust-retry.log` |
| Agent Runtime Rust | 201 passed / 36 ignored；`.test-results/context-integration-agent-runtime.log` |
| 相关浏览器用例 | 39 passed / 2 skipped；`.test-results/context-integration-ui-retry.log` |
| Catalog frontend-build | 3 steps passed；run `2026-10-04T12-30-35-610Z-b8e46bfd` |
| 最后一次 TypeScript | 4 projects / 706 maintained sources passed；`.test-results/context-integration-typecheck.log` |
| OpenSpec strict | 上下文准备、审批边界、延期连接器发行绑定三个 Change 均通过 |
| 源码职责门禁 / 所改 Rust 格式 | 通过；未调整限制或例外 |

Rust 两组结果存在重叠，不相加作为唯一用例数量。实际执行命令为：

- `cargo test -p sdable-desktop --lib context_ --no-default-features -- --nocapture`
- `cargo test -p sdable-desktop --lib agent_runtime:: --no-default-features -- --nocapture`
- `node quality/run-test-plan.ts frontend-build --no-report`
- `node node_modules/@playwright/test/cli.js test quality/cases/preview/agent-history.spec.ts quality/cases/preview/agent-turn-status.spec.ts quality/cases/preview/internal-activity-history.spec.ts quality/cases/preview/approval-review-presentation.spec.ts quality/cases/preview/subagent-interaction.spec.ts --workers=2 --reporter=line`

本次 Rust 构建显式选用系统现有 Xcode macOS SDK，关闭开发/测试调试符号与增量编译，未关闭 debug assertions。浏览器用例使用本机现有 Playwright 缓存。首轮 SDK 头文件缺失、浏览器路径错误和 fixture exports 缺失分别保留在 `context-integration-rust.log`、`context-integration-ui.log`，没有改写为通过。

测试二进制 SHA-256 为 `f4eaa1f13864228898f481002efd1d3dc5308ec32ace2ab85642dcc28b79d7e7`。维护版 Connector SHA-256 仍为 `fdfe3eea9d2a8e3b528cf12414e6e6cca3305829b0921633cb36d285d6d63cd8`。本地汇总为 `.test-results/context-integration-results.json`。

## 整合后真实 Codex 复验

首次申请因缺少此项凭据及网络使用的明确授权而被自动审批拒绝，测试未启动。用户随后明确授权在隔离临时 Session 中补跑；以下结果属于这次获授权的新执行，不改写此前拒绝记录。

2026-10-04 12:53:26.707–12:55:03.591 UTC，针对合并提交 `d3a65b998319829aa7f71f047a279014fa993395` 执行现有真实 ACP 用例。结果为 **1 passed / 0 failed / 0 ignored**，830 项未被该定向过滤器选择，测试耗时 96.89 秒。使用已安装的 Codex CLI `0.158.0-alpha.2.1`、Node `24.15.0` 及维护版连接器 `@sdable/codex-acp@1.12.0-sdable.1`；Host 测试二进制和 Connector SHA-256 与上节一致。

执行命令：`cargo test -p sdable-desktop --lib codex_automatic_context_compaction_emits_early_hint_clears_and_continues --no-default-features -- --ignored --nocapture`。测试在隔离临时目录中发送合成数字序列与计算提示，使用进程本地 loader 设置 2,500 token 自动整理阈值并启用所需观察配置，再加载未修改的维护版连接器；未修改用户全局配置。

| 路径 | 实际观察 |
| --- | --- |
| 新建 Turn | 完成两次真实 shell 调用；准备提示在正式 compaction Part 前出现，正式 Part 完成，Turn 终态无提示 |
| 同进程热恢复 | 实际执行 `session/load`，回放 2 条消息；同一 Provider Session 再完成两次真实 shell 调用、提前提示与正式压缩；使用与前一 Turn 不同的原生 Part ID，终态无提示 |
| ACP 进程停止后冷恢复 | 保持同一 Provider Session，未观察到准备提示，也没有补播旧提示；新 Turn 正常返回计算结果 `1125750` |

两次 Host 快照中，准备提示分别早于首个正式压缩 Part 14.516 秒和 19.502 秒；这是本次运行观察，不能用作固定时延承诺。三个 Turn 均未中断，最终完成临时 ACP runtime 清理。

原始 metadata-only 证据保存为 [live-context-integration.json](evidence/live-context-integration.json)，SHA-256 为 `5c805be3df2c7221e38785fa1cedb9f122cff79fc1487fb67d2e5a95f12247da`；包含能力协商、Host 快照和恢复结果，不包含凭据、内部 prompt 或模型回复正文。本地执行日志为 `.test-results/context-integration-live.log`。该证据补齐合成代码的真实 Codex/ACP/Host 路径，不等于合成后原生 UI、真实权限交互及取消/断连全矩阵的验收。

## 保留的限制

- Current coverage 可投影 1,548 条 Scenario，其中 33 条没有 Test Definition 关联；本轮涉及的两个 capability 共 162 条均有绑定。额外查询采用的全量零缺项断言未通过。两父提交的 Current 与 Catalog 内容完全一致，该观察没有引入新的门禁，也未扩大为修复任务；绑定与条数均不证明测试实际执行。
- 未重跑完整 Core/Host Catalog；既有 JSON 诊断断言、chat-activity 编译 fixture 和 App 总许可清单缺项仍按 [原 coverage](coverage.md) 保留，不能称全套或发布门禁通过。
- 获授权后的真实 Codex/ACP/Host 复验已通过，见上节。原生 UI 记录仍属于整合前材料；合成后的原生 UI、真实权限交互及取消/断连全矩阵没有重录，不能由本次三 Turn 验证替代。
- 连接器发行绑定和强制升级继续延期；本次不更改该范围。
