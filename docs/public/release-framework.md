---
type: Development Guide
title: 发布候选、版本定稿与 App 草稿交付
description: 说明 GitHub 发布工作流如何为每个已开放产品维护唯一 Release PR、在合并前核对版本与说明，并在 App 候选合并后交付可验收的安装包草稿。
tags: [sdable, development, release, github]
status: stable
generated:
  by: codex/gpt-6
  at: "2026-12-24T03:23:50Z"
sources:
  - id: packages
    resource: ../../release-please-config.json
    title: 发布单元与版本更新目标
  - id: candidate
    resource: ../../tooling/build/src/release/candidate.ts
    title: 发布基线、候选规划与产品开放范围
  - id: cli
    resource: ../../scripts/release-candidate.ts
    title: GitHub Actions 候选入口
  - id: workflow
    resource: ../../.github/workflows/release-candidate.yml
    title: 发布候选工作流
  - id: framework
    resource: ../../tooling/build/src/release/framework.ts
    title: 产品版本和变更影响检查
  - id: draft
    resource: ../../tooling/build/src/release/app-release.ts
    title: App 安装包草稿的提交绑定、摘要校验与重试语义
  - id: draftWorkflow
    resource: ../../.github/workflows/app-release-draft.yml
    title: App 安装包草稿工作流
---

[English](en-US/release-framework.md) · [文档首页](index.md)

# 发布候选与版本定稿

每个发布单元在自己的 `package.json` 中声明 `sdableDelivery.id` 和版本。单元根目录还包含 `version.txt` 和 `CHANGELOG.md`。首版仅开放 `app` 与 `connector-catalog`；`preview-web` 与 `preview-tauri` 继续首版暂缓。[^packages][^candidate]

| 发布单元 | 产品根目录 | tag 格式 |
| --- | --- | --- |
| `app` | `apps/desktop/` | `v<version>` |
| `preview-web` | `previews/web/` | `preview-web-v<version>` |
| `preview-tauri` | `previews/tauri/` | `preview-tauri-v<version>` |
| `connector-catalog` | `connectors/catalog/` | `connector-catalog-v<version>` |

## 建立与刷新候选

合入 `main` 后，GitHub 发布工作流按 Release Please 的提交类型、版本策略和 CHANGELOG 规则，为有产品变更的开放产品新建或刷新一张 Release PR。已有候选会随 `main` 前进刷新目标与新增范围，即使本次只有目录外共享改动。同一产品始终只有一张打开的候选；日常贡献不再提交产品标记文件。[^workflow][^cli]

在 Actions 的「准备发布」中选择一个已开放产品即可主动准备候选。工作流先返回已有候选；只有目录外共享改动且没有候选时，才从该产品最近公开发布的 tag 到当前 `main` 的完整变更补建候选。重复或并发请求返回同一张 PR；区间内没有提交时显示「没有新增提交」。首次发布从经审定的公开源码起始提交起计，并包含该提交。已登记过发布历史但找不到对应 tag 的产品，若审定公开源码起始提交已经记录同一版本（例如随首版公开源码上线的连接器目录 0.1.2），则以该起始提交作为上次发布基线，并以它界定 Release Please 的提交范围；否则报告缺失基线，不猜造 tag 或版本。[^candidate]

首版暂缓的两个 Preview 不在触发选项或自动处理范围内。

## 在候选中定稿

候选 PR 正文由工作流维护，包含：

- 产品上次公开发布的 tag（或首版公开源码起始提交）与本次目标 SHA；
- 从基线到目标的全仓比较链接；
- 候选版本与版本一致性结果；
- 产品 CHANGELOG 中该候选版本的段落；
- 基线至目标的待审提交，以及上次自动刷新后新增的提交；
- 本次自动刷新保留的人工修订文件。

维护者直接向候选分支提交版本或说明修订即可定稿。后续自动刷新会合并最新 `main`、保留这些提交，并在正文列出新增范围；版本与说明的取舍以最终候选文件为准。合并前的检查读取最终 `version.txt`、`package.json`、Release Please manifest、CHANGELOG 与产品镜像；App 还包括 `host/tauri.conf.json`、`host/Cargo.toml` 和根 `Cargo.lock`。不一致时检查指出具体文件并阻止合并。[^cli][^framework]

## 双语更新日志

在产品 `CHANGELOG.md` 的历史版本上方添加 `## Unreleased`，依次写 `### English` 和 `### 简体中文`，下一级标题用 `####`。工作流会把临时标题替换为候选版本。若没有预写说明，需在候选分支将自动收集的提交改写为双语定稿。应用和连接器目录分别校验语言顺序、正文、条目数量、行内代码与三段版本号。维护者还需核对术语、语义和升级风险。草稿和公开说明共用同一份定稿。

## 合并后的 App 安装包草稿

App Release PR 合入 `main` 后，「App release draft」工作流只在该 PR 的候选分支合并时出包；普通 PR、关闭未合并的 PR、其他产品的候选与直接推送都不会启动 macOS 打包。工作流检出该 PR 的合并提交，核对版本文件、Release Please manifest、CHANGELOG 与产品镜像，再以 production 配置、严格 notices、Developer ID 签名和正式更新公钥构建 DMG，并完成公证、staple、`stapler validate` 与 Gatekeeper 检查。[^draftWorkflow]

从已公证的 DMG 提取最终 App，保留内置 Git 和签名，生成带版本签名的更新归档和双语清单。四个附件分别校验 SHA-256 并留存，发布后由独立工作流验证公开下载和签名，再推进 app-updates 分支。工作流先把 DMG 与版本、合并提交、附件名、摘要、运行链接组成构建材料保存为 Actions artifact，再创建或补齐同版本 `v<version>` 的 Release 草稿。草稿正文记录合并提交、定稿说明、附件名、SHA-256 与构建记录；上传后回读远端附件并下载核对字节摘要，Step Summary 给出草稿链接。工作流不会公开 Release，维护者验包后在 Releases 页面点击 Publish release。[^draft]

同版本重试先回读已有 tag、Release 目标提交与附件：相同提交和摘要复用既有结果，缺件用本次验证的同一批字节补传，上传响应未知时以远端回读为准；补齐或复用附件后同步刷新草稿正文。对原合并提交重新运行或 GitHub 重跑时优先复用已保存的构建材料；手动跨运行可指定原运行 ID（`material-run-id`），材料过期或没有留存时才重新构建验证。已公开的 Release、同 tag 不同提交以及同名不同摘要的附件会报告冲突并保留现场，不会覆盖。公证或最终验证失败时停在打包阶段，不创建或上传草稿；修复运行条件后可对原合并提交重新运行工作流重建验证。真实 Apple 签名、公证、GitHub 草稿下载与原生安装验收需要具备发布凭据的环境单独记录。[^draft]

## 本地核对

```sh
pnpm release:check
pnpm release:candidate verify --product app
pnpm release:candidate verify --product connector-catalog
```

`release:check` 核对产品版本与 Release Please manifest 的一致性；`verify` 额外核对指定产品的 CHANGELOG 版本段落，供候选 PR 的合并检查使用。自动候选、Push 与 PR 创建由工作流使用 `RELEASE_PLEASE_TOKEN` 完成；候选 PR 由该凭据创建，合并检查才会随 PR 事件触发。本地命令不读取或保存凭据。[^cli]

影响归属仍由 `tooling/build/src/release/framework.ts` 计算，只作为测试与内部判断使用，不再要求贡献者登记发布意图。

本地模拟验证可以证明候选规划、分支累积、人工修订保留与空基线行为；实际 GitHub PR、Actions 运行链接、合并与公开产物仍需以真实远端执行记录单独验收。

[^packages]: [Release Please 配置](../../release-please-config.json)
[^candidate]: [发布候选规划实现](../../tooling/build/src/release/candidate.ts)
[^cli]: [发布候选命令入口](../../scripts/release-candidate.ts)
[^workflow]: [发布候选工作流](../../.github/workflows/release-candidate.yml)
[^framework]: [版本与影响检查实现](../../tooling/build/src/release/framework.ts)
[^draft]: [App 安装包草稿实现](../../tooling/build/src/release/app-release.ts)
[^draftWorkflow]: [App 安装包草稿工作流](../../.github/workflows/app-release-draft.yml)
