# Agent 连接 · 数据与运维

[六域索引](README.md) · [升级方案](#升级方案) · [验收标准](#验收标准) · [贯通验收](README.md#从设置到真实会话) · [本域四方评估](../agent-foundation-assessment.md#数据与运维)

**重启后能读回什么，状态和诊断依据是什么？** 按项目、会话和事件身份保存用户可见历史及来源，提供离线读取、分页、补缺与诊断。原生历史由 Provider 持有。配置、连接、授权和送达结论沿用产生它们的上下文。

| 模块 | 独立评估的问题 | 代码入口 |
| --- | --- | --- |
| 17 持久化、历史与恢复 | 本地可见历史、旧记录缺口、原生补齐与投递事实能否区分？ | [本地存储](../../../crates/sdable-core/src/session/history.rs) · [历史读取](../../../apps/desktop/host/src/agent_runtime/session_controller/history/local.rs) |
| 18 状态、诊断与维护 | 运行状态、诊断与可执行的修复操作能否追溯到原始事实？ | [状态汇总](../../../apps/desktop/host/src/commands/application/agents/agent_connection_projection/mod.rs) · [诊断](../../../apps/desktop/host/src/agents/diagnostic_text.rs) |

## 交接条件

离线读取无需重新启动 Agent。若本地记录缺失，核对可见事件是否到达 [交互与执行](execution.md) 13，再查本地提交与分页。只有显式补齐需要按原绑定调用 [运行时](runtime.md) 10。显示的连接状态与实际不符时，应区分 [接入与管理](access.md) 的配置检查和 [运行时](runtime.md) 的活跃连接。

## 升级方案

**目标**　升级后即使 Agent 离线，用户仍可读回已保存的工作，也能分辨当前连接、投递和恢复状态。

- **17**　保留项目内的可见消息、原图引用、进度和投递事实。先读本地窗口，仅在显式补缺时按原绑定读取原生历史。按事件身份合并，保留本地原话、来源和缺口。
- **18**　沿用现有状态汇总。让运行时报告实例、阶段和退出事实，区分配置测试、实时连接、历史可读和消息送达。将修复动作指向发生故障的入口，复用诊断脱敏。

**范围与取舍**　不引入第二份全文日志或原始协议存档。保留项目现有格式与原绑定。若后续确需迁移，先在旧项目副本验证读取、升级和备份恢复。

## 验收标准

| 模块 | 触发操作 | 通过条件 |
| --- | --- | --- |
| 17 | 完成含重复图片引用的多轮会话，断开 Agent 后重启并翻阅至少两页 | 离线可见已保存的正文、图片位置和顺序，翻页无重项。打开和滚动产生零次 Agent 启动、零次业务派发。 |
| 17 | 流式回复部分保存后异常退出，另有一条排队或待核对输入 | 只恢复已保存的进度，明确标记中断。原有排队或未知状态仍可区分，不伪造完整回复，不自动重发。 |
| 17 | 打开旧项目副本，先禁用原连接，再以重叠页面两次补齐同一缺口 | 缺口存在时明确提示。补齐后不覆盖本地原话、不重复事件、不据回放改变授权或投递结果。 |
| 18 | 配置检查通过后让连接空闲退出，再制造认证失败并从 Settings 修复 | 按需启动与认证阻塞可以区分。Settings 和 Chat 对相同连接事实给出一致解释。修复后显式发送一次只新增一轮。 |
| 18 | 将合成密钥放入错误输出，复制诊断，再让旧错误晚于新连接返回 | 诊断含可定位的阶段与原因，界面、复制文本和保留日志不含合成密钥。旧失败不覆盖新连接状态。 |

**验收证据**　对照[本地存储回归](../../../crates/sdable-core/src/session/history/tests.rs)、[连接状态测试](../../../apps/desktop/host/src/commands/application/agents/agent_connection/connection_state_tests.rs)与脱敏诊断样本。保留离线时的进程启动次数、翻页前后事件清单、缺口和未决队列对比。

## 回归入口

保存两页会话，关闭应用并使原连接不可用。重新打开应能离线翻页，未确认的消息仍为未知。恢复原连接后补齐缺口不得改写本地原话或重复提交。见[离线读取](../../../apps/desktop/host/src/agent_runtime/session_controller/history/local/tests.rs#L216)、[重复补页](../../../crates/sdable-core/src/session/history/tests.rs#L110)和[本地历史变更](../../../openspec/changes/persist-local-session-history/design.md)。

相关规格见 [session-history](../../../openspec/specs/agent-collaboration/session-history/spec.md)。

本地历史变更涉及 [session-history](../../../openspec/changes/persist-local-session-history/specs/agent-collaboration/session-history/spec.md)。
