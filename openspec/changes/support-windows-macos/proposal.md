# Windows 与 macOS 共用桌面架构

## Why

同一项交付功能要在两端维护一份实现。当前宿主、服务和打包各自判断系统，甚至在能编译时仍可能拒绝执行或无法核实清理结果。先固定责任边界、建立可复用的验证入口，再逐项兑现产品能力。

## What Changes

- [架构与现状](design.md)以 dev 的 2069f98cd 为基线，首批目标为 macOS Apple Silicon 与原生 Windows x64。WSL 仅为可选执行环境候选。
- [工程约束](engineering.md)定义功能和修复如何共用实现、如何在两台原生运行器证明相同结果、何时必须阻断。区分已接线与目标门槛。
- [实施清单](tasks.md)按 ADR-0002 对每项变更给出复用依据、依赖、完成条件和未决风险。[调研](references.md)保留参照提交与不适用条件。
- 已落地 Node 探测、构建目标表、原生文件身份与进程监管入口。Core 存储与 Host 的部分调用链已迁入，双端工作流检查共享用例和原生附加场景。见[验证记录](verification.md)。

## Capabilities

### New Capabilities

本次不发布新的桌面能力。工程变更按已有纯工程迁移方式声明 skip_specs。本提案描述后续分批交付范围，不宣称 Windows 可安装或可生产使用。

### Modified Capabilities

保持 [运行入口选择](../../specs/application-platform/runtime-selection/spec.md)、[连接关闭](../../specs/agent-collaboration/provider-runtime/spec.md)、[退出](../../specs/application-platform/shutdown/spec.md) 与现有 macOS 行为。后续实现产品行为前分别在原归属提交 delta，尤其是 [Git 分发](../../specs/managed-toolchain/git-runtime/spec.md)、[构建发行](../../specs/release-verification/distribution/spec.md)、[更新](../../specs/application-platform/software-update/spec.md) 与 [预览控制](../../specs/service-runtime/control-session/spec.md)。逐项比对 Current 和 active，不把 macOS 专属条款直接推广到 Windows。

## Impact

本分支的工程切片涉及 node-runtime-probe、native-filesystem、process-supervisor、Core 存储、Host 日志与采集、ACP、构建清单、quality、CI 和内部工程文档。后续迁移跨越 Core、Host、TS 服务、预览后端和构建。沿用 [依赖边界](../../../docs/dependency-boundaries.md) 与 [统一托管进程的现有方案](../unify-managed-process-execution/proposal.md)，不另立退出所有者。当前产品默认值、用户的 Shell 命令、项目布局、凭据和签名流程不变。
