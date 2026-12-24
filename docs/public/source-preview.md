---
type: Development Guide
title: 0.1.0 源码预览与构建
description: 说明 Sdable 0.1.0 源码预览的支持范围、构建环境、可取得的输入、命令与预期产物。
tags: [sdable, development, build, release]
status: stable
generated:
  by: codex/gpt-6
  at: "2026-12-24T03:23:50Z"
sources:
  - id: package
    resource: ../../package.json
    title: 仓库开发命令、Node 版本与 pnpm 版本约束
  - id: setup
    resource: ../../tooling/build/src/application-build-context.ts
    title: 应用构建上下文与随包资源准备入口
  - id: packaging
    resource: ../../apps/desktop/scripts/package-tauri.ts
    title: macOS 应用与 DMG 打包入口
  - id: bundle-check
    resource: ../../tooling/build/src/check-tauri-bundle.ts
    title: 正式应用包的资源与隔离检查
  - id: workflow
    resource: ../../.github/workflows/production-build.yml
    title: 生产构建工作流、签名输入与产物路径
  - id: distribution
    resource: ../../openspec/specs/release-verification/distribution/spec.md
    title: 工作区准备与正式产物隔离的 Current 行为
  - id: macos
    resource: ../release/macos.md
    title: macOS 发布准备与验收门禁
---

[English](en-US/source-preview.md) · [文档首页](index.md)

# 状态与范围

本文仅保留 [0.1.0 源码预览](https://github.com/sdablehq/sdable/tree/v0.1.0)的历史构建记录。当前正式版请见[安装与升级](install.md)。本文只说明如何从源码构建和检查这份快照，不表示已经完成正式发布、Apple 签名、公证或真实 App/Agent 验收。

首版生产 App 停用受管 Preview；Web 与 Tauri Preview Bundle 及其公开 Catalog 不在首版发布范围。Preview 相关命令仍可能用于测试材料，但不构成首版公开能力。[^distribution] [^macos]

# 构建环境

- Apple Silicon macOS。`pnpm setup` 按 `aarch64-apple-darwin` 获取锁定的 Cargo 依赖，打包目标为 macOS 应用与 DMG。
- Node.js 24 或更新版本。仓库脚本以 TypeScript 直接执行；正式 App 不随包提供 Node 运行时。
- pnpm 11.5.0。版本由根 `package.json` 的 `packageManager` 固定。
- 支持 Rust edition 2024 的稳定工具链，以及 Xcode Command Line Tools 提供的 macOS SDK。
- DMG 打包需要 macOS 的 `hdiutil`。生产签名与公证还需要 Apple Developer ID、公证凭据和 Tauri 更新签名私钥；这些材料不得提交到仓库。[^package] [^workflow]

OpenSpec 运行包和 MCP Host 由仓库准备到 `.runtime/`，不要求单独安装 Node 之外的 OpenSpec CLI。仓库的 OpenSpec 操作要求 Node.js `>=22.20.0`，开发与构建命令要求 Node.js 24 或更新版本。

# 可取得的输入

- `pnpm-lock.yaml` 与 `Cargo.lock`：锁定的 JavaScript 与 Rust 依赖。
- 根 `package.json` 的 `setup` 脚本：安装锁定依赖、获取 Apple Silicon Cargo 依赖，并准备 App 随附的 OpenSpec 运行包、MCP/ACP sidecar 与第三方声明。
- `config/` 下的应用配置。`test` 环境使用本机 `.runtime/local-delivery/` 材料；`production` 环境不启用 Preview 交付或发布。

# 命令

从仓库根目录执行：

```sh
pnpm setup
pnpm typecheck
pnpm build
```

`pnpm setup` 是一次性准备入口；任一步失败会阻断后续步骤。[^setup] `pnpm build` 执行严格类型检查和 App 前端构建，不替代运行 App 的验收。

检查与测试：

```sh
pnpm check
pnpm check:release
pnpm test:fast
pnpm test:full
pnpm check -- --list
```

`pnpm check` 运行快速确定性计划；`pnpm check:release` 运行完整本地发布计划，包括 Core、Runtime、生产构建和浏览器场景；`pnpm test:fast` 与 `pnpm test:full` 使用当前可编辑测试集；`pnpm check -- --list` 查看可用计划与叶子检查。完整 Core、Host 与前端构建通过 Catalog 入口执行。真实 Agent、原生 App 和签名材料检查是独立叶子，需要各自环境，不属于确定性计划。[^distribution]

打包 macOS 应用：

```sh
pnpm package:app
pnpm package:dmg
```

`pnpm package:app` 生成 `.app` 并运行正式产物检查；`pnpm package:dmg` 是独立安装包路径，依赖 macOS `hdiutil`。生产构建需要按[生产构建工作流](../../.github/workflows/production-build.yml)提供 Apple 签名、公证与 Tauri 更新签名输入。没有这些输入时，不要宣称已生成可发布的签名产物。[^packaging] [^workflow]

# 预期产物

- `target/release/bundle/macos/Sdable.app`：macOS 应用包。
- `target/release/bundle/dmg/Sdable_0.1.0_*.dmg`：DMG 安装包；实际文件名以打包工具输出为准。
- `apps/desktop/.runtime/` 与 `target/release/` 下的其他文件：构建中间产物，不是公开下载材料。

`pnpm package:app` 的检查会核对可执行文件、OpenSpec 资源以及 Node 与 Preview 运行时未被随包捆绑。检查通过只证明该包的资源边界，不证明 Apple 签名、公证、真实安装、真实 Agent 或公开下载已经完成。[^bundle-check] [^macos]

# 验证范围

本文的命令、输入与产物路径按 0.1.0 仓库脚本、配置和生产工作流核对；本次文档 Change 没有执行完整构建、打包或全量测试。构建指引应由总 Change 在最终快照复跑，并分别记录编译、执行、正式产物隔离和真实 App/Agent 验收结果。源码预览的构建成功不等于 Ready、Human Accept 或正式发布。

[^package]: 根 `package.json` 固定 Node、pnpm 与各构建脚本。
[^setup]: 准备入口按锁定依赖和实际资源准备 App 材料。
[^packaging]: 打包入口区分 `.app`、`.dmg` 与调试包，并在非调试路径运行产物检查。
[^bundle-check]: 正式产物检查验证资源与测试运行时隔离，不证明签名或公开可用。
[^workflow]: 生产工作流列出签名输入、DMG 路径和产物保留范围。
[^distribution]: Current 行为规定工作区准备共享应用材料，并区分测试装配与正式产物。
[^macos]: macOS 发布准备文档区分构建、签名、公证、真实安装和公开交付。
