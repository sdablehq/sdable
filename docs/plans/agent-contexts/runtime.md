# Agent 连接 · 运行时

[六域索引](README.md) · [升级方案](#升级方案) · [验收标准](#验收标准) · [贯通验收](README.md#从设置到真实会话) · [本域四方评估](../agent-foundation-assessment.md#运行时)

**哪个进程和连接在服务这次会话，谁能释放它？** 接收实例和已经授权的执行环境，建立或恢复指定会话，返回实际驱动、连接身份、原生会话和释放结果。业务层选择工作区和权限，运行时负责落实并说明限制。

| 模块 | 独立评估的问题 | 代码入口 |
| --- | --- | --- |
| 08 进程与连接生命周期 | 启动、预热、占用、断线和退出由谁收尾？ | [Supervisor](../../../apps/desktop/host/src/agent_runtime/supervisor.rs) · [进程所有权](../../../apps/desktop/host/src/agent_runtime/acp_process.rs) |
| 09 执行环境与隔离 | 实际工作目录、环境和授权范围是否符合本轮输入？ | [工作区绑定](../../../apps/desktop/host/src/agent_runtime/session_controller/turn_workspace.rs) |
| 10 原生会话管理 | 打开、恢复与关闭是否始终指向原绑定？ | [原生会话](../../../apps/desktop/host/src/agent_runtime/acp_turn_session.rs) · [SDK 宿主](../../../apps/desktop/host/src/agent_runtime/sdk_host.rs) |

## 交接条件

驱动支持哪些操作查 [协议与适配](protocol.md) 06、07。停止当前轮次的用户意图由 [交互与执行](execution.md) 12 处理。运行时报告资源是否退出，不据此判断消息是否送达。只需离线读历史时直接查 [数据与运维](history.md) 17。

## 升级方案

**目标**　一次获取确定当前驱动和资源归属。后续操作沿用它，旧连接只清理自己持有的资源。

- **08**　在现有 Supervisor 中记录驱动、本次获取身份与实际资源占用。沿用 Rust 进程控制、预热和空闲回收。区分新获取与借用，关闭和失败补偿都核对原持有者。
- **09**　启动和恢复时核对实际目录、附加路径、环境和本轮已授予的权限。将路径传递与实际隔离保证分别报告。
- **10**　让历史读取、追加、停止、释放使用同一次会话绑定。区分只读、按原身份恢复执行和显式新建。迁走 [Supervisor](../../../apps/desktop/host/src/agent_runtime/supervisor.rs) 与[追加入口](../../../apps/desktop/host/src/agent_runtime/steering.rs#L365)里重复的通道选择。

**范围与取舍**　保持现有原生会话 ID、进程回收和工作区约束。迁移时旧会话由原持有者收尾，释放未确认时禁止另一驱动接管写入。

## 验收标准

| 模块 | 触发操作 | 通过条件 |
| --- | --- | --- |
| 08 | 同一会话并发打开两次，再令一次打开失败或取消 | 兼容请求只获取一份运行资源。失败只清理本次新增的资源，借用的会话仍能工作。 |
| 08 | 让空闲回收、项目停止和应用退出相遇，再送达旧退出事件 | 原资源只结清一次，旧事件不释放新连接。结束后无遗留测试进程、等待者或工具通道。未完成清理有可定位的诊断。 |
| 09 | 尝试用另一目录或不兼容权限复用已打开的会话 | 不得在错误目录或旧授权下派发。记录实际执行目录和权限，无法满足必要隔离时阻止执行。 |
| 10 | 本地只读、空闲回收后续聊、原写入者未释放时恢复 | 本地浏览不启动 Agent。续聊恢复原生身份且只发一次。原身份不可用时保留绑定和重试原因，不自动创建替代会话。 |

**验收证据**　对照[并发获取测试](../../../apps/desktop/host/src/agent_runtime/acp_turn_session/acquisition_tests.rs)、[目录绑定测试](../../../apps/desktop/host/src/agent_runtime/session_controller/turn_workspace/tests.rs)与真实冷启动记录。保留获取、借用、释放的次数和前后原生会话身份。

## 回归入口

空闲释放后按原身份续聊。若恢复失败，原绑定仍可重试，清理完成前不得争抢原进程。见[恢复失败与资源释放](../../../apps/desktop/host/src/agent_runtime/acp_turn_session/bridge_recovery_tests.rs#L431)和[空闲回收](../../../apps/desktop/host/src/agent_runtime/session_controller/idle_reclamation/tests.rs)。

相关规格见 [provider-runtime](../../../openspec/specs/agent-collaboration/provider-runtime/spec.md) · [provider-sessions](../../../openspec/specs/agent-collaboration/provider-sessions/spec.md) · [session-identity](../../../openspec/specs/agent-collaboration/session-identity/spec.md)。

本地历史变更涉及 [provider-sessions](../../../openspec/changes/persist-local-session-history/specs/agent-collaboration/provider-sessions/spec.md)。
