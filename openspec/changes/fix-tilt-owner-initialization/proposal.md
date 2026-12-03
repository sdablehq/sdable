# 修复首次 Tilt 启动的 owner 初始化顺序

## Why

生产入口 attempt_runtime_lifecycle 以空 RunSpec.directory 请求编排。编排先调用 ownership::claim，新 owner 因而得到相对路径 Tiltfile，被现有绝对路径校验拒绝，外层报告 Preview 50511。现有测试 fixture 预填绝对目录，遗漏真实输入。

## What Changes

- 由 Tilt 编排在申领 owner 前确定本代目录；所有权核查后再创建目录、冻结材料与启动进程。
- 测试 fixture 使用生产入口的空目录，补充首次启动、进程失败、停止后重试与代际材料一致性的回归。
- 保留严格校验、writer lease、既有恢复与 Provider 清理边界。
- live smoke 复用现有 Bundle 装配、writer helper 与存储声明准备，消除手工复制源码导致的夹具缺项。

## Capabilities

### New Capabilities

无。

### Modified Capabilities

- workspace-runtime：在「Tilt 执行 Attempt 依赖图」保留既有 Scenario，并明确首次目录归属和失败后重试。

## Impact

修复位于 workspace_tilt 编排入口。不改 owner JSON 结构、数据版本或历史迁移，不修删用户回执。
相关 active Change consolidate-storage-and-unify-upgrades、unify-managed-process-execution 与 deliver-managed-components 保留各自存储、进程及组件交付边界。
本次由外部开发工具施工；工程验证不等于原生 App、真实 Agent 或 Human Accept，Current 尚不推广。

## 交付设计同步边界

2026-10-06 仅同步共享 Requirement 的 Tilt 缺失准入条款，使其与 [受管交付 delta](../deliver-managed-components/specs/workspace-runtime/spec.md) 一致。缺失返回未就绪、显式安装及安装后重试由该交付 Change 拥有，仍为 Proposed；本 Change 既有实现和验证只证明目录初始化、运行代际与恢复，不证明新增安装行为。Current 推广须合并双方完整 Requirement 与 Scenario，不能覆盖另一方的差量。
