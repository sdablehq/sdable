---
type: Documentation Standard
title: Sdable 对外文档标准
description: 使用 OKF v0.2 组织面向用户、开发者与 Agent 的公开技术知识。
tags: [sdable, agent-capabilities]
status: stable
generated:
  by: codex/gpt-6
  at: "2026-12-24T03:23:50Z"
sources:
  - id: okf
    resource: https://github.com/GoogleCloudPlatform/open-knowledge-format/blob/main/SPEC.md
    title: Open Knowledge Format v0.2
---

[English](en-US/documentation-standard.md) · [文档首页](index.md)

# 适用范围

新建或实质性改写的对外技术文档采用 Open Knowledge Format（OKF）v0.2。默认文档包为 `docs/public/`；独立发布包须明确根目录。内部施工日志、OpenSpec 和许可证保持各自用途，不强制迁入此包。

# 中英文同步

中文保留原路径，英文使用 `en-US/` 下的对应路径，页面双向链接。同次更新两份文档，核对示例、警告、平台限制、命令、版本号与链接。应用和连接器目录默认分别生成英文更新日志，可补充简体中文。模型模式要求双语。

# 格式

OKF 使用 Markdown 与 YAML frontmatter；概念文件必填非空 `type`，保留 `index.md` 与 `log.md` 作为索引和历史文件。根索引可声明 `okf_version`，其他索引不带 frontmatter。[^okf]

Sdable 额外要求概念文件包含 `title`、单句 `description`、`tags`、`status` 和真实的 `generated`。这些是项目约定，不应称为 OKF 的全部必填字段。

| 字段 | Sdable 约定 |
| --- | --- |
| `type` | 使用 Capability、Architecture、Integration Policy 等明确的知识类型。 |
| `status` | 表达文档成熟度；`stable` 表示可供阅读，不代表实现完成或 Human Accept。 |
| `generated` | 记录实际作者或工具和带时区的更新时间，不虚构人员身份。 |
| `sources` | 记录可追溯来源；对上游事实的正文归因使用匹配 source id 的脚注。 |
| `verified` | 只记录真实内容核验事件；格式检查不等于内容核验或人工审核。 |
| `stale_after` | 有明确失效时间时填写；版本敏感内容须说明基线和验证范围。 |

按知识主题拆分概念，用 `index.md` 提供分组入口。概念间使用标准 Markdown 相对链接；源码位置使用仓库相对路径或公开 URL。对外内容不包含个人绝对路径、凭据、用户对话或施工往返。

# 能力说明结构

以 Sdable 能力为主轴按用途分类，每类包含定义、输入与结果、责任边界、实现方式、逐 Agent 映射和支持范围。共享工具路径与原生协议路径分别描述；未知写“未验证”，尚未接入写“未接通”。文档不将未来目标写成现有能力。

产品行为仍由 OpenSpec 管理。能力接入原则见[发现与接入](agent-capabilities/integration.md)，新增行为须先更新 delta 和 coverage。

# 验证与发布

交付前解析 YAML、检查必填项和时间格式、索引覆盖、内部链接、来源脚注与敏感信息。格式通过不自动添加 `verified`，也不证明运行时兼容。

分发借鉴内容时保留其许可证、归属和修改说明；不要暗示上游官方背书。仓库第三方材料的许可独立核对，不因文档采用 OKF 而改变。

[^okf]: Google Cloud Open Knowledge Format v0.2，格式、索引和来源规则见官方规范。
