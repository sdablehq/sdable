# 开发与构建说明

使用正式版请查阅[安装、备份与回退](public/install.md)，开发环境见[从源码构建](../README.zh-CN.md#从源码构建)。[0.1.0 源码预览](public/source-preview.md)仅保留历史构建说明。

## Windows x64 本机回归

本机使用 Git for Windows、Node 24、pnpm 11.5.0、Rust stable MSVC、Visual Studio 2022 的 x64 C++ 工具与 Windows SDK、CMake。建议使用短工作目录。中文代码页下在构建进程中给 MSVC 追加 `/utf-8`，避免语音依赖的 C++ 源文件按本机代码页解析。以下命令在仓库根目录的 PowerShell 中执行。

```powershell
$env:CL = "$env:CL /utf-8"
$env:CARGO_INCREMENTAL = "0"
$env:CARGO_PROFILE_DEV_DEBUG = "0"
$env:CARGO_PROFILE_TEST_DEBUG = "0"
pnpm.cmd install --frozen-lockfile
node tooling/build/src/fetch-desktop-dependencies.ts
cargo fetch --locked --manifest-path quality/checks/rust-imports/Cargo.toml
pnpm.cmd check:architecture
cargo test --locked -p native-filesystem --test windows
cargo test --locked -p process-supervisor --test windows
```

按[桌面工作流](../.github/workflows/desktop-contracts.yml)生成测试构建后，设置 `$env:SDABLE_TEST_CUA_PIPE = "1"` 并执行 `pnpm.cmd check:components`。该项用临时签名和驱动，Host 校验私有管道，独立 Worker 核对 SDK 元数据中的驱动 PID，并在没有桌面操作的情况下退出。此流程不授予桌面控制权。

运行浏览器用例时，Chromium 的真实可执行文件与资源路径都应短于 Windows 路径限制。若已有本地浏览器缓存，可用 `PLAYWRIGHT_BROWSERS_PATH` 指定短路径。构建与回归不要并发占用同一个 Cargo 输出目录。启动 WebView 和安装器的脚本保留隔离运行器限制。

## OpenSpec 运行时

OpenSpec 驱动的项目初始化、Current 语义和语义写入要求 Node.js `>=22.20.0`。生产打包固定 OpenSpec `2.1.1`，将包内容放在 `openspec/package`，并在旁边准备 `openspec/node_modules`；包自身的嵌套依赖仍属于包树。Sdable 不随包提供 Node 运行时。

当前构建从应用环境、标准路径和常见版本管理器位置解析已有 Node。用户可在 Settings 选择其他已检测运行时或显式可执行文件。Settings 不在挂载时探测；实际 OpenSpec 操作校验持久选择，低于下限时明确失败，不静默回退。Sdable 不下载 Node；缺少运行时会阻止依赖 OpenSpec 的操作，而不是阻止项目进入。

## 基础组件交付

Tilt、CUA 驱动、语音模型和 Kata 内核分别发布，使用同一个[签名与发布实现](../tooling/build/src/component-asset.ts)和 [Host 生命周期](../apps/desktop/host/src/base_component.rs)。组件归档独立于主应用和 Preview。打开设置只读取本地安装。刷新时检查 Tilt、CUA 和 Kata 的签名目录，语音模型按本机固定版本检查，在下载时验证签名目录。安装或升级需显式操作。Windows 仍未开放原生控制。

| 目标 | 命令或入口 |
|---|---|
| 本地回归 | `pnpm check:components` 使用内存中的临时签名密钥和隔离目录。优先取缓存，缺少时下载当前平台 Tilt 和双端 CUA 固定归档。只对当前系统做安装验收 |
| 准备带签名的本地物料 | `pnpm package:tilt --env test` 和 `pnpm package:cua --env test`。后者也可用 `pnpm local-delivery:cua`。打包需要与当前配置公钥匹配的 `SDABLE_PREVIEW_SIGNING_KEY` |
| 导入已有签名物料 | `pnpm local-delivery:prepare` 准备 Tilt 与 Preview。加 `--with-cua` 校验已准备的 CUA，或用 `--cua-catalog FILE` 导入外部签名目录及其相邻归档。导入不需要签名私钥 |
| 本地语音回归 | 设置 `SDABLE_TEST_SPEECH_MODEL` 为已有 GGUF 的绝对路径后执行 `pnpm check:components`，用临时密钥验证安装、损坏检测、卸载与离线导入。未提供模型时跳过真文件用例 |
| 准备语音目录 | `pnpm package:speech --env test --model FILE` 校验本机模型并写带签名的测试目录。使用与其他组件相同的密钥配置。已有签名可用 `pnpm local-delivery:prepare --speech-model FILE --speech-catalog CATALOG` 导入，无需私钥。测试目录含本机路径，禁止发布 |
| 生产语音目录 | `pnpm package:speech --env production --model FILE` 校验原件，仅生成 `third-party/speech/.runtime/dist/catalog.json`。在应用上线前发布到 `delivery.speech.catalogUrl` 并验证在线下载。两个平台共用该目录，不上传模型 |
| 本地 Kata 回归 | 在 Apple Silicon 上设置 `SDABLE_TEST_KATA_ARCHIVE` 为固定归档的绝对路径后执行 `pnpm check:components`。若另设 `SDABLE_TEST_KATA_RUNNER` 指向编译好的 `sdable-preview-host`，还会验证 Swift 的 `probe`、`prepare`、摘要拒绝和跨进程锁冲突，无需启动虚拟机 |
| 准备 Kata 目录 | `pnpm package:kata --env test --archive FILE` 校验归档并签名。已有签名可用 `pnpm local-delivery:prepare --kata-archive FILE --kata-catalog CATALOG` 导入。测试目录引用本机文件，禁止发布 |
| 生产 Kata 目录 | `pnpm package:kata --env production --archive FILE` 仅生成 `third-party/kata/.runtime/dist/catalog.json`。发布到 `delivery.kata.catalogUrl` 并核验下载，再发布支持托管内核的 Web Preview 和 Host。目录引用固定的上游归档，不上传内核 |
| 生产候选 | 在对应原生目标用 `pnpm package:tilt --env production` 或 `pnpm package:cua --env production` 生成候选。命令只写本地，不上传 |

Tilt 和 CUA 的候选输出位于 `third-party/<组件>/.runtime/dist/`。发布者先核对归档和下载地址，再发布目录。默认发布地址按 `<组件>-v<版本>` 分组，归档名使用 SHA-256 及相应的扩展名。macOS 使用 `catalog.json`，Windows 使用 `catalog-windows-x86_64.json`。测试环境可在 `test.local.json` 分别配置 `delivery.<组件>.catalogUrl` 和 `publishing.<组件>.artifactBaseUrl`。本地与生产来源不能互相回退。

Host 只接受当前平台清单固定的版本与摘要。升级组件时同步修改 `third-party/<组件>/distribution*.json` 并验证调用方兼容性。之前开发分支安装的同摘要 CUA 首次点升级时校验原有文件并补签名收据，无需重下驱动。没有匹配签名目录时保持原文件，暂不能启动驱动。

语音模型的[固定清单](../third-party/speech/distribution.json)使用内部交付版本，`1.0.0` 对应当前 Qwen3-ASR 0.6B 的 Q8_0 文件。生产目录只指向受信任的上游提交。清单不可用时新下载失败，已装模型和离线导入仍可用。设置中的「通用」和「基础组件」共享进度和取消操作。旧版安装从原位置读取，应用不在启动时搬迁 811 MiB 的文件。每次加载到内存前验证 SHA-256，卸载保留用户从其他位置导入的原件。

[Kata 内核](../third-party/kata/distribution.json)仅供 macOS arm64 的 Web 隔离运行使用。用户在「基础组件」安装一次，项目共用 `preview-runtime/components/kata`。安装时先核对签名目录，再尝试复用已打开项目的 `assets/kernel/vmlinux`。只复制长度和摘要都匹配的文件，保留旧缓存。没有可复用文件才下载归档，按固定成员名读取普通文件，跳过上游的符号链接，再校验内核本身。安装完成后可以离线读取收据。

Host 在探测和启动时传递已验证的路径、长度和摘要，运行器复核并持有共享锁到退出。使用中不能升级或卸载。旧 Web 包缺少 `preview-host/managed-kernel-v1` 时需先更新。缺少组件时隔离启动明确失败，不会改用本机进程。Windows 不显示该组件。

### 运行时下载清单

| 对象 | 管理边界 |
|---|---|
| Tilt、CUA 驱动、语音模型、Kata 内核 | [基础组件](../apps/desktop/host/src/base_component.rs)负责签名验证、受限下载、临时文件、发布、版本识别和卸载。二进制按目标平台解包，模型直接使用原始数据 |
| Web 与 Tauri Preview | [Bundle 安装器](../apps/desktop/host/src/preview_bundle/delivery/publication.rs)已复用[传输与发布](../apps/desktop/host/src/managed_component_delivery.rs)。保留独立签名格式、服务协议兼容性和活跃服务保护。Provider 仅携带自己的客户端 SDK |
| macOS Web 隔离内核 | [Host](../apps/desktop/host/src/base_component/kata.rs)负责交付，[Apple 后端](../previews/web/native/Sources/SdablePreviewHost/main.swift)只读取已校验的内核并持锁 |
| 容器初始化镜像与项目镜像 | 同一 Apple 后端通过 ImageStore 取 vminit 与项目声明的 OCI 镜像。运行时管理分层、引用、平台和共享回收。项目镜像跟随项目配置，禁止卸载一个组件时删除共享层 |
| Agent 目录和连接器依赖 | [连接器管理](../apps/desktop/host/src/agent_connectors/npm_directory.rs)与 [npm 安装器](../packages/node-operations/src/registry/registry-operation.ts)处理发布通道、锁文件和依赖树。保留专用校验，避免将 npm 依赖树视为单个归档 |
| 应用自身更新 | [更新器](../apps/desktop/host/src/commands/application/lifecycle/app_update/mod.rs)使用独立的应用签名、平台安装器与重启流程。组件密钥不能替代应用签名 |

Node 由使用方提供。OpenSpec、随应用交付的 Git 以及本机辅助程序属于构建物料。项目命令自行安装的依赖不归基础组件卸载。新增由 Sdable 选定来源、版本和摘要的独立运行时文件，默认走基础组件。涉及镜像、包管理器或应用升级时，在表中记录专用安装器和共享资源的归属。

## 双端候选和原生验收

[迁移清单](../openspec/changes/support-windows-macos/remaining.md)区分本地证据、原生验收和正式放行。默认开发和普通推送不需要生产证书。

- `pnpm check:components` 通过临时签名目录验证 CUA 与 Tilt。Desktop contracts 手动输入 `verify_components` 可在两端执行。Windows x64 的 `verify_cua_pipe` 或本机环境变量 `SDABLE_TEST_CUA_PIPE=1` 额外验证管道归属和正常退出，不发送桌面输入。生产控制仍关闭。
- `node quality/tools/container-isolation.ts` 需要已准备好的 Docker Linux 引擎和脚本固定的镜像。记录平台、只读挂载、工作区污染、端口、临时写入、冷启、并发、停止和重启。Windows 实测合格前保留明确的不支持结果。
- `node quality/tools/update-signature.ts` 仅使用临时密钥和样本。Windows 生产工具 `pnpm package:windows-update` 在干净的 Windows x64 原生检出重新构建并验证 NSIS 及内部程序，输出 `target/release/bundle/windows-update`。由签名环境提供受信证书、时间戳服务、7-Zip 与更新签名。合并命令为 `pnpm package:merge-updates <macos-update目录> <windows-update目录>`。两端用同一提交，来源回执仅随留存材料保存。
- 正式流程默认仍为 macOS。切换前先准备受保护的 `windows-release` 环境和带 `sdable-release` 标签的专用 Windows x64 运行器。核对 `SDABLE_WINDOWS_SIGNER_THUMBPRINT`、`SDABLE_WINDOWS_TIMESTAMP_URL` 和现有更新签名配置。在目标发行合并前启用仓库变量 `SDABLE_DUAL_UPDATE=1`，此时自动单端草稿暂停。手动从 main 调用 [Production build](../.github/workflows/production-build.yml)，勾选 `windows-update`，可指定已合入 main 的完整 `windows-commit`。随后在 [App release draft](../.github/workflows/app-release-draft.yml) 填同一提交和 `windows-update-run-id`。重试已留存材料只传 `material-run-id`。已有 Windows 渠道不能退回单端清单。
- 以上流程仅构建候选。生产客户端仍按 `productionFeedTarget` 限制更新发现。签名安装、断网恢复、失败升级与回退验证通过后，才能单独调整支持范围。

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
