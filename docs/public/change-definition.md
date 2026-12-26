---
type: Capability
title: 变更描述与 OpenSpec
description: 用独立的用户意图与 OpenSpec 文档包表达变更并限定创建和编辑的目标。
tags: [sdable, change, openspec]
status: stable
generated:
  by: codex/gpt-6
  at: "2026-12-24T03:23:50Z"
sources:
  - id: definition-delta
    resource: ../../openspec/specs/change-definition/fixed-material/spec.md
    title: Change 区分意图与当前适用方案的 Current 行为
  - id: revisions
    resource: ../../openspec/specs/change-definition/revisions/spec.md
    title: 已建 Change 的修订与专用确认 Current 行为
  - id: host-save
    resource: ../../openspec/specs/change-definition/delivery/spec.md
    title: Human 确认后由 Host 直接保存完整方案的 Current 行为
---

[English](en-US/change-definition.md) · [文档首页](index.md)

# 能力定义

变更使用 `title` 标识工作，使用 `description` 保存用户意图、愿景和边界。Description 可以粗略，无需预先写成完整执行方案。可选的 OpenSpec 文档包包含 Proposal、Design、Specs、Tasks，分别表达具体改动与影响、技术方案、行为要求与场景、实施步骤。该行为已进入 `change-definition` Current；具体变更仍需经过自己的确认、Ready 和 Human Accept，本文不代表任何变更已被验收。[^definition-delta]

# 展示与结果

在「新建变更」中填写标题和变更描述，可选定稿作为参考材料。从定稿发起时会预选该版本。选择材料不会自动生成验收项。准备定义时，将每份定稿关联到一个或多个已有验收项，确认前核对具体范围。未采用的定稿应先从草稿移除。开始实施后，实施者和独立复核者按相同版本对照验收项。更换定稿或调整适用范围需要重新确认定义。

详情上方展示 Description，下方通过横向子 Tab 展示 OpenSpec。没有有效 OpenSpec 时保留 Description 并明确提示。主动更换基准分支需要二次确认；取消不写入，确认后清除整个 OpenSpec 及其派生的验收项。单纯查看页面或同一分支出现新提交不触发这项清除。

# Agent 入口与责任

共享工具 `sdable_create_change` 保留简单标题和 Description 的轻量创建。完整方案由 Agent 通过 `sdable_create_definition_plan`、`sdable_edit_definition_plan` 和 `sdable_list_definition_plans` 形成 Definition Plan；Human 在专用确认面确认精确内容后，由 Host 读取已保存的 Review 并提交给 Core。不再向 Agent 提供完整方案写入工具，也不再要求 Agent 重传文档包。Project 完整方案创建独立 Draft；已有 Draft 的保存保留当前 Description。该保存边界已进入 change-definition Current；测试失败与未验证范围单独保留。[^host-save]

确认后的保存与重试沿原命令、原 Review 和材料 commit 执行。普通聊天、Provider 断连或新未确认方案不撤销已接纳保存；真实业务版本冲突仍拒绝覆盖。创建 Draft 后物化失败时，重试继续同一个 Draft；界面区分已创建与完整保存。

Running 的 `sdable_propose_definition_revision` 提议修改现有 OpenSpec；Description 必须匹配当前意图，或匹配 Human 已单独提交的 Description 修订。提议不等于应用，仍需专用确认。执行冻结统一称为 FrozenDefinition，不是用户填写的另一份正文。[^revisions]

这些约束由共享 Host/Core 路径执行，各 Agent 通过实际准入的工具目录使用。不新增 Agent 原生协议方法；不能从本次本地测试推断所有 Provider 已验证。

Description 与 OpenSpec 分离前的旧字段 JSON 不转换为新的完整方案协议，也不据此推断 Human 确认。Host 保存升级会保留已有的真实 Review、明确确认、原 Turn 与材料基础；只有这些持久事实齐备时，才可沿原命令显式恢复。缺少真实确认或原材料时拒绝保存，不从普通历史消息补出批准。[^host-save]

# 验证范围

Description 与 OpenSpec 分离的历史验证覆盖 Core 持久化、Host 创建和编辑目标约束、真实本地 MCP 传输、前端确认解析和浏览器子 Tab。

Host 直接保存的实际验证范围以对应 Change 的验证记录为准；内部施工记录不随公开源码发布。Codex、Claude Code、Cursor 和 OpenCode 共享同一 Host 确认入口；这不构成各 Provider 原生协议或真实 Agent 路径已验证的声明。

[^definition-delta]: Current 规定 Change 保存 Description 和可选的已确认 OpenSpec，并由 Human 确认建立新的适用基础。
[^host-save]: 专用 Human 确认、Host 保存与原命令恢复由 change-definition 的 Current Spec 定义。
[^revisions]: Current 规定修订工具按可选字段形成提案，Running 与 Ready 的修改在专用确认后才应用。
