# 按 Spec 影响选择新增工作的处理方式

状态：Proposed。方案形成于 2026-10-06；工程实施已获用户授权。此方案、后续代码提交及自动化验证都不代表 SDable Definition 确认、Human Accept、合并或发布。

## Why

此前的 Changes 总体会话在无影响或影响未知时要求 Human 选择工作方式。明确的实施请求和已检查的行为契约足以决定直接修改或准备 Review。

现有系统已经具有通用选项输入、简单和完整 Draft 创建、Project 源目录会话、Agent 原生文件/命令工具及原生权限处理。新增行为应复用这些能力，不再建立并行的分类服务、工作流状态或执行器。

## What Changes

- 仅在未绑定 Subject 的 Changes Project Session 中，对 Human 明确希望落实的具体工作检查相关 Current Spec、active Change 与实现。
- 确认行为契约不变时，在当前 Project Workspace 直接修改、验证并提交本任务。确认需要增删改 Requirement 或 Scenario 时，直接通过现有工具准备完整 Definition Review。两条路径都省去工作方式问答。
- 影响未知时，只澄清缺少的事实。普通讨论、否定、引用和假设仍按其实际语义处理。Human 明确请求简单方案时，仍可展示标题与 Description 等待确认。
- 后续发现影响时保留已有编辑并停止直接提交，转完整 Review。commit 失败或结果未知时保留现场，明确续跑后先检查 Git 状态。
- 通用问答、原生权限、Definition 确认与 Human Accept 各自承担现有职责。

## Capabilities

- `change-definition` 定义按 Spec 影响分流和当前 Session 直接修改路径。
- `agent-tool-access` 保留通用问答，工作方式分流无须该交互。

## Impact

生产改动集中在 `apps/desktop/resources/prompts/session/project-work.md`、Core 的 Agent 输入装配和 Host 工具说明。Agent 作语义判断，Host 拥有 Session、Turn、工作目录、原生权限和现有确认合约。Current Spec 继续记录已成立的行为，拟议行为以本 Change 的 delta 为准。

## 完整方案保存条款转交（2026-10-14）

确认后的完整方案创建与保存已由 [change-definition Current](../../specs/change-definition/spec.md) 规定为 Host 命令；对应实施与证据见归档。历史验证记录保留其运行时的旧分流与保存接口。
