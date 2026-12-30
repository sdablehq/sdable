## Context

安装、认证、模型探测和实时连接具有不同的有效期。需要让用户能核对当前选择与实际启动的依据。

## Decisions

接续前两项。沿用凭据写入回读、首次接入和现有布局。对照 Orca 的就地修复、Zed 的来源分离、T3 的实例状态。由 Rust 生成带选择身份的快照。保留旧会话的真实状态，拒收旧选择的探测结果。

## Existing Behavior

- [保存选择](../../../apps/desktop/host/src/commands/application/agents/agent_connection/mod.rs)在程序或认证选择变更时，先撤销对应验证，再提交并发布。自定义入口当前比较整条定义，需要单独核查只改名的影响。
- [模型发现](../../../apps/desktop/host/src/commands/application/agents/agent_model_discovery/mod.rs)已经核对模型与 Node 代次。[现有回归](../../../apps/desktop/host/src/commands/application/agents/agent_model_discovery/tests.rs)覆盖失效后迟到的成功和失败。继续复用这些代次。
- [设置投影](../../../apps/desktop/src/features/settings/useApplicationAgents.ts)按配置版本接收目录。验证在 A 的读取未完成时切换到 B，B 的目录先被应用，A 的成功或失败均不得覆盖它。还要检查 B 的目录到达前，旧模型是否会显示成当前可用项。现有逻辑只重置连接分层，仍保存旧目录供读取。
- 详情的启动依据需要与实际会话核对。仅靠目录版本一致，无法证明进程使用了对应的可执行文件、模型和账户。

## Risks / Trade-offs

- 切换期间旧探测返回。选择从 A 改为 B，A 的模型发现晚于 B 返回时，需验证详情显示 B 的来源和结果，A 的结果不得覆盖 B 或改变连接提示。
- 保存后重启。在设置中完成认证与模型验证，重启应用后用相同选择发起新会话时，需验证程序和模型与设置来源一致，认证失效时可定位到当前 Agent 的修复操作。

## Migration Plan

不改持久化格式。先用隔离配置回归，再切换调用入口。回退时恢复原入口，不重复派发已有请求。
