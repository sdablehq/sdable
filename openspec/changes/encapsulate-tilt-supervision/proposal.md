# 收敛 Attempt 的 Tilt 编排模块边界

状态：设计提案，尚未实现。已复现的首次 owner 初始化缺陷由相邻 [fix-tilt-owner-initialization](../fix-tilt-owner-initialization/proposal.md) 修复；该修复及其通过的测试不等于本设计已经完成。

## Why

当前 workspace_tilt 已有模块组织，但调用边界仍暴露 RunSpec.directory、逐 binding 观测、has_recorded_owner 与 recover_orphan/stop_resource 的顺序。启动请求和冻结运行记录使用同一类型，使测试能够预填本应由编排生成的目录。停止与删除调用方分别组合恢复、Tilt 停止和 Provider 清理，难以从模块入口验证完整生命周期。

需要按实际责任建立可独立构造和验证的 Attempt 编排模块，使 Human Preview、Agent、Run/Resume、退出与删除复用相同的技术运行边界。

## What Changes

- 收紧现有 workspace_tilt，提供按 Project 绑定的 Attempt 编排接口：start、stop、inspect、logs、metrics。
- 区分调用请求与内部完整 RunSpec；generation、Tiltfile、owner 路径、PID 和端口仅由模块产生。
- Host 持有一个监督对象，测试可构造独立实例；复用稳定 writer lease 约束跨实例、跨进程写入。
- 整组停止收敛为一个入口，内部执行依赖逆序、现有 owner 核查、Tilt/worker/Provider 收束与停止确认。
- 查询不执行恢复或产生资源；Host 从统一观察投影现有服务状态，保留 Core、ActionExecution、Provider 与 Capture 的权威边界。
- 按真实公共入口建立单元、模块集成、真实 Tilt 和原生/Agent 分层验收。

## Capabilities

### New Capabilities

无新用户动作。

### Modified Capabilities

- workspace-runtime：新增模块边界约束，支撑既有启动、观察、停止、恢复及隔离场景。

## Impact

详见 [design.md](design.md) 的调用方清单及迁移顺序。此设计不增加暂停、挂起或自动重启能力，不改变 Current 的业务准入或持久格式。
与 active unify-managed-process-execution 共用进程执行方向，不能再建立第二个通用执行器；deliver-managed-components 继续拥有 Tilt 的获取和安装。
