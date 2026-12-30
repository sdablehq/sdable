# Agent 连接 · 接入与管理

[六域索引](README.md) · [升级方案](#升级方案) · [验收标准](#验收标准) · [贯通验收](README.md#从设置到真实会话) · [本域四方评估](../agent-foundation-assessment.md#接入与管理)

**用户配置了哪个 Agent，它具备启动条件吗？** 接收用户选择、配置版本和主机环境，给出可定位的实例、启动参数、认证状态与修复操作。用途继承、显式选择失效后是否允许换用另一项由 Sdable 决定。

| 模块 | 独立评估的问题 | 代码入口 |
| --- | --- | --- |
| 01 驱动注册与实例管理 | 同一驱动的两个入口能否独立选择和移除？ | [目录](../../../apps/desktop/host/src/agents/catalog.rs) |
| 02 环境与组件管理 | 检测、安装和真实启动指向同一制品吗？ | [组件维护](../../../apps/desktop/host/src/agent_connectors.rs) |
| 03 账户与凭据 | 认证结果属于当前入口和账户吗？ | [认证](../../../apps/desktop/host/src/commands/application/agents/agent_authentication.rs) |
| 04 配置与设置服务 | 保存、重启和工作入口能否读回同一份配置？ | [连接详情](../../../apps/desktop/host/src/commands/application/agents/agent_connection) |

## 交接条件

入口或账户选错留在这里。入口正确但模型不可用交给 [协议与适配](protocol.md) 07。启动条件齐全却无法建立会话交给 [运行时](runtime.md) 08。连接事实正确但页面仍显示过期状态交给 [数据与运维](history.md) 18。

## 升级方案

**目标**　让用户在 Settings 中确认的入口、账户和参数，成为下一次实际启动的依据。

- **01**　沿用现有目录和稳定 ID。让自定义入口的新增、编辑、移除与启动都引用同一项。已保存的历史绑定不随显示名改变。
- **02**　保留组件安装器。核对程序来源、版本和更新占用检查，更新失败时继续指向可用制品，并提供重试入口。
- **03**　保留系统钥匙串和现有认证流程。切换入口、账户或凭据后，旧探测只能更新原选择。移除登记和撤销凭据分开处理。
- **04**　沿用 Sdable 设置控件和 Rust 选择逻辑。保存后回读实际值，区分待生效、已生效和需修复。将配置测试与实时连接分别交给 18 展示。

**范围与取舍**　本轮不迁移实例 ID、不重做设置页。若同一驱动确需多套账户同时在线，再联合 03、04、18 评估实例化。

## 验收标准

| 模块 | 触发操作 | 通过条件 |
| --- | --- | --- |
| 01 | 新增两个自定义入口，改名其中一个，再移除另一个 | 未移除项的 ID、配置和历史引用不变。已移除项不再可新选，显式引用显示不可用，不静默换用别项。 |
| 02 | 隔离环境中模拟组件校验失败，随后修复重试 | 失败不启用损坏制品，不中断另一 Agent。修复后，启动记录的路径和版本与设置一致。 |
| 03 | 用合成密钥切换账户，让旧认证结果最后返回 | 当前账户保持新状态。读回值与写入值相同，界面和诊断无明文。移除登记不误删其他账户凭据。 |
| 04 | 编辑带空格、空字符串的参数和含等号的环境值，保存后重启 | 回读顺序和值不变，测试子进程逐项核对一致。保存冲突时保留草稿并提示，旧值仍可核对。 |
| 04 | 设置默认 Agent 和单独的 Discuss 覆盖，重启后分别从两个入口发送 | 使用默认值的入口与 Discuss 各命中预期选择。显式选择失效时可以就地修复，原草稿保留。 |

**验收证据**　保留脱敏后的设置回读、启动路径与模型核对结果。自定义参数用[测试子进程](../../../openspec/changes/preserve-custom-agent-launch-inputs/tasks.md)，修复入口用[浏览器回归](../../../quality/cases/settings/settings-connection-repair.browser.vitest.test.tsx)，默认与覆盖用真实工作入口。

## 回归入口

切换账户后让旧检查最后返回。新配置重启后仍生效，旧检查不覆盖新状态。对照[设置分层测试](../../../quality/cases/agent/agent-connection-layers.page.vitest.test.ts)与[真实发消息记录](../../../openspec/changes/unify-agent-settings-and-launch-status/verification.md)，分别核对页面与进程。

相关规格见 [connection-preparation](../../../openspec/specs/agent-collaboration/connection-preparation/spec.md) · [intent-selection](../../../openspec/specs/agent-collaboration/intent-selection/spec.md)。
