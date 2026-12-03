> 2026-10-15 部分推广记录：“Attempt 执行失败补偿保留主错误并可恢复”与“Change 启动采用显式依赖执行计划”两个完整 Requirement（7 个 Scenario）已随 Attempt 系统契约推广至 Current，原 active 差量中的对应条款已移除。其他 Requirement 继续 Proposed。下文原实施记录和未验证边界保留为历史，不因本次推广改写通过结果；详见推广记录。

## Why

Attempt 已具备启动、运行基础、Service Binding、Host owner 与部分补偿，但 Preview stop 仍跨用了 Agent 停止准入：Current 同时要求请求等待 Agent 与活动 Turn / lease 拒绝，实际实现又只等待而未取消。静态控制占用先拒绝，使旧控制撤销到不了。Service remove、Tilt 多代目录、Capture 文件提交和外层 Workspace 补偿尚未形成同一精确可恢复收口。

本 Change 将 Attempt 执行与资源回收补成当前受支持 owner 范围内可执行、失败、恢复、验证的闭环。方案提出、实现提交、真实运行证明及 Human Accept 分别记录；本次开发仍在外部受治理工作树执行，不声称 SDable 已自托管。

## What Changes

- 移除“Preview 释放等待 Agent 但保持有界且可见”，明确 Preview 与 Agent Session / Turn 生命周期独立；普通 stop 不请求、等待、取消或冻结 Agent。
- 完整修改 managed-execution 的启动依赖计划 Requirement：后台已调度目标 / Provider 失败保留业务与 transport 收尾，不自动关闭 Preview；创建补偿只处理 Start 本次发布代次，显式组合停止继续归各 owner。
- 精准替换 stop 准入：活动 Turn / 静态 lease 不拒绝，旧控制依据失效，真实在途实例操作仍有界互斥；保留 start 的既有门禁和空 Service 的合法 Attempt 语义。
- 收敛同一 Attempt 及运行代次的 owner 枚举与目录回收，复用 Service、Tilt、Browser、Cua 的实际归属和回执；stop / 重新 start 保留 Change Workspace、已登记 Capture 及既有日志策略；已授权最终删除移除所属 Binding、私有 Capture 与运行目录，独立 Evidence、正式审计和共享材料按各 owner 处理。
- 完善已有 Run / Resume / ApproveRun 补偿的错误传播、未完成事实和中断重试；不声称原来没有补偿。
- 为 Capture 生成后接纳失败和显式删除失败窗口定义可恢复结果，不将 Capture 与 Evidence 合并。
- status 复用既有同源环境事实工厂，区分配置 / 冻结目标、运行和可观察性，停止不等于配置或能力消失。
- 协调既有 active Change：Web 共享现场沿用本 Change 的独立 stop；可选工具与复核同源规则继续由 `align-evidence-review-contract` 拥有；资源 owner、缺包回收及 Bundle 交付仍由 `guard-preview-bundle-uninstall` 拥有。

## Impact

- 受影响能力：`preview-runtime`、`workspace-runtime`、`managed-execution`、`storage-compatibility`；不修改 Current，不扩展到全仓重构或新业务聚合。
- 受影响实现边界：Preview lifecycle / Controller、Attempt execution / stop、Project / App 组合关闭、Host resource owner、Workspace 补偿、Capture 文件与记录、环境事实工厂及对应投影。
- 不改变：Human 显式“接管并取消 Turn”、Definition / Candidate / Ready / Accept 权威、Bundle 卸载提交语义、证据历史、未知来源兼容范围。
- Attempt 删除使用目录外一份已停止范围 receipt 与原子退役目录，Host ManagedJson 新 kind `attempt-runtime-removal` v1 单独登记；无历史来源或虚构 v0→v1，不改 RuntimeStore / Core layout。receipt 固化精确 settled owner 与 source / retired 路径；Capture 以 hard-link marker 和正式记录收束，Workspace 保留新旧保护并传播补偿失败。中断后无法证明本次新建的旧 Workspace 保持未确认，不新增统一 create/remove trait 或 Workspace 持久模型。

## 组合关闭与公共进度的后续边界（2026-10-16）

harden-resource-closure-and-nested-progress 复用本 Change 的精确代次、独立 Preview、Capture 和删除 receipt，已推广 Current：增加终态目录删除前确认使用者已收束，以及公共可选子步骤接入。本 Change 仍拥有原回收与补偿规则；普通 Preview stop 不因此请求或等待 Agent，启动失败补偿仍只处理本轮取得范围。不得用新包的规划覆盖本文件的历史实施与未验证边界。
