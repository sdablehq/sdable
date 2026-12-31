---
type: Engineering Capability
title: 工程检查与实机验收
description: 按用户与开发者目标选择实机旅程，分别记录工程检查与产品结果。
tags: [sdable, testing, engineering]
status: draft
generated:
  by: OpenAI Codex
  at: "2026-12-31T08:40:30Z"
sources:
  - id: journeys
    resource: ../../docs/plans/golden-journeys.md
    title: Golden Journeys
  - id: commands
    resource: ../../package.json
    title: CLI
  - id: behavior
    resource: ../../openspec/specs/release-verification/catalog/spec.md
    title: Release verification
---

[English](en-US/testing-workbench.md) · [文档首页](index.md)

# Golden Journey

从[旅程清单](../../docs/plans/golden-journeys.md)选择用户或开发者的实际目标，用真实桌面应用完成。用户可以用自定义 Claude 配置完成一件工作。开发者可以从 Settings 依次选择各个受支持的 Agent，分别发起真实对话，逐个判断能否使用。[^journeys]

把版本、起点、观察到的结果和未验证项记在 PR 或发布记录中。涉及破坏性操作时用可丢弃的副本。缺少凭据时标记受阻，证据中不记录秘密。

# 工程检查

在仓库根目录运行 `pnpm test:fast`，直接检查当前工作区的架构、类型和发布结构。首次离线检查前运行 `cargo fetch --locked --manifest-path quality/checks/rust-imports/Cargo.toml`。工具直接返回退出码和失败信息。[^commands]

在已准备好的 Mac 上运行 `pnpm test:full` 或 `pnpm check:release`，额外检查 Rust、真实旧库升级、前端构建和已有的应用包。需要本地可读的历史提交。发布验收应使用独立检出和对应候选包，单独记录实机旅程的结果。[^behavior]

# TypeScript 工程检查

`pnpm typecheck` 检查生成接口、应用、工程脚本和检查工具。详见[分项命令](../../quality/README.md)。旧报告保留原始运行范围。

[^journeys]: 旅程清单记录起点、实际操作与可观察结果。
[^commands]: 仓库根目录的包配置定义工程检查命令。
[^behavior]: 发布验证规格区分工程检查和实际产品结果。
