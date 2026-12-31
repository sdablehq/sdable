## 1. 本地历史

- [x] 1.1 重开离线多页会话，核对图片、顺序和连接准备次数。
- [x] 1.2 核对中断片段、未知投递与暂停队列。
- [x] 1.3 保留空窗口的缺口提示，显式补齐并核对重复页面。

## 2. 诊断

- [x] 2.1 验证命令输出、可复制响应和本地日志的密钥脱敏。
- [x] 2.2 核对配置通过、连接空闲、认证阻塞和旧错误迟到。
- [x] 2.3 在隔离旧项目副本和真实连接复核离线启动次数、修复入口和单次发送。

## Verification

基线为 `af9413284` 加本次工作树改动。与[接入验证](../verify-agent-launch-selection/tasks.md)共用 macOS 无头 Vitest 5 个文件 79 项，全部通过。本变更通过 OpenSpec 严格校验。

| 模块 | 操作和证据 | 结果 |
| --- | --- | --- |
| 17 | `history::local::tests::offline_read_is_stable` 重开后核对两页共四条事件、两处同图引用、两次读取均不要求准备连接，轮次仍为两轮 | Rust 通过 |
| 17 | `restart_mid_stream_reads_only_admitted_messages_and_never_resends` 核对中断、未知结果和暂停队列。`gap_without_local_messages` 核对空缺口只允许显式补齐，`verified_replay_cannot_replace_local_input` 和 Core 的 `overlapping_recovery` 核对重叠去重 | Rust 通过，`AgentHistoryStatus.browser.vitest.test.tsx` 缺口提示与重试入口通过 |
| 18 | `agent_connection::connection_state_tests` 和 `agent_connection_projection::recovery_tests` 分辨当前连接与配置，`agent_preparation::tests::authentication_failure` 拒绝旧结果 | Rust 通过，`agent-connection-layers.page.vitest.test.ts` 连接分层和复制诊断通过 |
| 18 | `cli_failure_redacts_plaintext_and_json` 检查带前缀的合成密钥，保留阶段 modelCatalog、退出码 7 和参数错误。`host_diagnostics::tests::local_records_redact` 核对本地记录 | Rust 通过 |

旧测试项目副本实际移除一条消息后做两轮重叠补齐。该路径的 ACP 进程注册表计数为零。真实 Claude 认证修复后，原草稿单次发送新增一轮。

[六域验收记录与实测限制](../../../docs/plans/agent-contexts/verification.md)
