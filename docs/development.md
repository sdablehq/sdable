# 开发与构建说明

使用正式版请查阅[安装、备份与回退](public/install.md)，开发环境见[从源码构建](../README.zh-CN.md#从源码构建)。[0.1.0 源码预览](public/source-preview.md)仅保留历史构建说明。

## OpenSpec 运行时

OpenSpec 驱动的项目初始化、Current 语义和语义写入要求 Node.js `>=22.20.0`。生产打包固定 OpenSpec `2.1.1`，将包内容放在 `openspec/package`，并在旁边准备 `openspec/node_modules`；包自身的嵌套依赖仍属于包树。Sdable 不随包提供 Node 运行时。

当前构建从应用环境、标准路径和常见版本管理器位置解析已有 Node。用户可在 Settings 选择其他已检测运行时或显式可执行文件。Settings 不在挂载时探测；实际 OpenSpec 操作校验持久选择，低于下限时明确失败，不静默回退。Sdable 不下载 Node；缺少运行时会阻止依赖 OpenSpec 的操作，而不是阻止项目进入。

## 基础组件交付

Tilt 和 CUA 分别发布，使用同一个[签名与发布实现](../tooling/build/src/component-asset.ts)和 [Host 生命周期](../apps/desktop/host/src/base_component.rs)。组件归档独立于主应用和 Preview。打开设置只读取本地安装。点击「基础组件」的刷新按钮才会检查签名目录，安装或升级需显式操作。Windows 仍未开放原生控制。

| 目标 | 命令或入口 |
|---|---|
| 本地回归 | `pnpm check:components` 使用内存中的临时签名密钥和隔离目录。优先取缓存，缺少时下载当前平台 Tilt 和双端 CUA 固定归档。只对当前系统做安装验收 |
| 准备带签名的本地物料 | `pnpm package:tilt --env test` 和 `pnpm package:cua --env test`。后者也可用 `pnpm local-delivery:cua`。打包需要与当前配置公钥匹配的 `SDABLE_PREVIEW_SIGNING_KEY` |
| 导入已有签名物料 | `pnpm local-delivery:prepare` 准备 Tilt 与 Preview。加 `--with-cua` 校验已准备的 CUA，或用 `--cua-catalog FILE` 导入外部签名目录及其相邻归档。导入不需要签名私钥 |
| 生产候选 | 在对应原生目标用 `pnpm package:tilt --env production` 或 `pnpm package:cua --env production` 生成候选。命令只写本地，不上传 |

候选输出位于 `third-party/<组件>/.runtime/dist/`。发布者先核对归档和下载地址，再发布目录。默认发布地址按 `<组件>-v<版本>` 分组，归档名使用 SHA-256 及相应的扩展名。macOS 使用 `catalog.json`，Windows 使用 `catalog-windows-x86_64.json`。测试环境可在 `test.local.json` 分别配置 `delivery.<组件>.catalogUrl` 和 `publishing.<组件>.artifactBaseUrl`。本地与生产来源不能互相回退。

Host 只接受当前平台清单固定的版本与摘要。升级组件时同步修改 `third-party/<组件>/distribution*.json` 并验证调用方兼容性。之前开发分支安装的同摘要 CUA 首次点升级时校验原有文件并补签名收据，无需重下驱动。没有匹配签名目录时保持原文件，暂不能启动驱动。

## 合入主分支

通过拉取请求合入 `main`。合并前同步最新的 `main`，等待当前提交的必需检查完成。普通贡献和发布候选都运行前三项。最后一项在普通 PR 上按条件跳过，发布候选必须实际通过。

| GitHub 检查 | 验证内容 |
| --- | --- |
| [Rust and TypeScript dependency boundaries](../.github/workflows/dependency-boundaries.yml) | 生产模块依赖方向和违规反例 |
| [Project SQLite layout and migration](../.github/workflows/project-layout.yml) | 用目标分支与待合入内容分别建库，比对布局和版本，运行核心迁移用例 |
| [Desktop project upgrade and reopen](../.github/workflows/project-layout.yml) | 在 macOS 上运行历史库副本、带数据样例和异常数据反例，验证桌面端升级、数据保留和重开 |
| [Verify release candidate](../.github/workflows/release-candidate.yml) | 校验对应产品的版本、清单、更新说明及镜像文件 |

在完整克隆的 Apple Silicon Mac 上，从仓库根目录复验数据库检查。先同步远端引用，并确保本地包含已发布的 `v0.1.0` 对应提交。

```sh
pnpm run setup
python3 quality/checks/project-layout.py origin/main
cargo test --locked -p sdable-core --lib -- project_storage::database::upgrade authority_storage::upgrade_v21
python3 quality/checks/project-layout.py --desktop-upgrade
```

布局 21 在打开旧项目时一次性转换 Change 定义。旧方案中独有的正文和修订建议进入历史记录，只有能唯一匹配验收项的定稿才成为 Definition 引用。未匹配的要求保留原文，草稿需重新确认。若转换会改变运行中或待验收变更的已确认范围，本步会回滚并指出变更 ID。请在原版本中处理该变更后再升级。

历史命令的原始载荷与摘要保存在项目库的 `project_upgrade_archive`，仅用于追溯。运行时只读标准回执。旧讨论也只在库内归档，不再授权执行者读取。升级用例覆盖重开、重复命令、回滚和重试。

最后一条命令在临时目录用已发布的 `v0.1.0` 源码创建布局 1 的空项目，并把副本交给桌面端。另一个带数据样例包含变更草稿、方案回执和项目原则。反例会故意改变字段、写入意外默认值、删除或重复记录。三条指定用例必须分别报告成功。若用例改名，同步更新[检查入口](../quality/checks/project-layout.py)并检查运行日志中的实际用例。无需提供个人数据库、Agent 账户或签名凭据。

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
