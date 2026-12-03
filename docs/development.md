# 开发与构建说明

面向源码预览使用者的环境、输入、命令和预期产物见
[0.1.0 源码预览与构建](public/source-preview.md)。本文保留仓库内部的工程说明，避免与公开指南形成第二套构建入口。

## OpenSpec 运行时

OpenSpec 驱动的项目初始化、Current 语义和语义写入要求 Node.js `>=22.20.0`。生产打包固定 OpenSpec `2.1.1`，将包内容放在 `openspec/package`，并在旁边准备 `openspec/node_modules`；包自身的嵌套依赖仍属于包树。Sdable 不随包提供 Node 运行时。

当前构建从应用环境、标准路径和常见版本管理器位置解析已有 Node。用户可在 Settings 选择其他已检测运行时或显式可执行文件。Settings 不在挂载时探测；实际 OpenSpec 操作校验持久选择，低于下限时明确失败，不静默回退。Sdable 不下载 Node；缺少运行时会阻止依赖 OpenSpec 的操作，而不是阻止项目进入。

本机 staging Registry 凭据的位置与显式用法见[本机开发凭据](public/local-development-credentials.md)。

## 检查入口

仓库开发命令要求 Node.js 24 或更新版本。维护的源码脚本以 TypeScript 直接执行；随包运行时入口仍为 JavaScript。TypeScript 工程检查的边界见[测试工作台](public/testing-workbench.md#typescript-工程检查)。

```sh
pnpm install
pnpm typecheck
pnpm build
pnpm check
pnpm check:release
pnpm check -- --list
```

`pnpm build` 验证 TypeScript/Vite 打包，不替代原生选择器、视觉动效或真实 App 的运行验收；它只构建 App 与内部 MCP Host。Preview 运行时使用独立构建与打包命令：

```sh
pnpm build:preview:web
pnpm build:preview:tauri
pnpm package:preview
```

`pnpm package:preview` 在 `previews/web/.runtime/dist/` 与 `previews/tauri/.runtime/dist/` 下为每个 Preview 写入签名归档和 `catalog-v1.json`。测试配置读取 `pnpm local-delivery:prepare` 准备的本地 Catalog；首版生产 App 停用 Preview 交付。

首次设置 Preview 签名时，使用
`node tooling/build/src/generate-preview-signing-key.ts` 生成密钥对，写入 `.runtime/`。只提交匹配的公钥
`packages/preview-contracts/resources/preview-bundle-public-key.txt`。打包通过
`SDABLE_PREVIEW_SIGNING_KEY` 取得私钥文件路径。生产 Web Preview 构建还需要
`SDABLE_PREVIEW_CODE_SIGN_IDENTITY` 指定的 Developer ID 身份，并对发布归档公证。
App 只有在用户从 Settings 显式安装后才会下载 Preview 运行时。

`pnpm check` 运行快速确定性计划；`pnpm check:release` 运行完整本地发布计划，包括 Core、Runtime、生产构建和 Playwright Preview/Browser 场景。`pnpm check -- <check-id>` 运行单个叶子检查；`pnpm check -- --list` 查看可用计划和检查。需要凭据或原生环境的 live 检查保持为显式叶子，不进入确定性计划。`pnpm package:app` 在打包后运行聚焦的产物检查，核对可执行文件、OpenSpec 资源和 Node/Preview 运行时的刻意缺席；聚合发布权威仍由 `pnpm check:release` 单独执行。

生产 macOS 应用包使用 `pnpm package:app`。锁定的 OpenSpec 包与清单会进入 `Sdable.app` 资源；Node 仍是显式运行时能力，不随包捆绑。`pnpm package:dmg` 是独立安装包路径，依赖宿主 `hdiutil`，必须在能够创建和调整临时镜像的 macOS 发布主机上验证；`.app` 构建成功不证明 DMG 门禁。

另见[产品原则](refactor/product-principles.md)、[OpenSpec](../openspec/specs)和
[macOS 发布准备](release/macos.md)。
