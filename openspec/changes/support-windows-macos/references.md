# 参考实现与复用边界

按 [ADR-0002](../../../docs/adr/ADR-0002-engineering-principles.md) 从调用、失败路径和测试取证。以下为固定快照的源码审查，未运行上游产品，未引入其源码。P、B 编号见 [实施清单](tasks.md)。

## 本地核验补充

- 对照下列固定快照，沿用 Orca 的进程归属校验、T3 Code 的服务适配器分工与 Zed 的平台能力入口。具体实现复用本仓库的依赖清单、Rust syn 扫描、TypeScript AST 和反例夹具。CI 与本地共用同一规则。

- 继续沿用下列 Orca、T3 Code、Zed 的平台分层取舍。Windows 适配器直接复用仓库的 `service-runtime/dispatcher`、`RunAuthorization` 和 `withRunOperation`。核对本机 npm 的 Arborist 读取锁文件顺序后，拒绝会覆盖已校验锁的 `npm-shrinkwrap.json`。用 Docker 的 CID 文件、已绑定命名空间和自动删除处理不同阶段的退出。对创建已提交但 CID 丢失的场景，复用引擎创建事件和 inspect 逐项复核。事件仅作为找回完整 ID 的证据。窗口之外的历史不作推断。
- Windows 复用 Tauri 的 WebView 就绪回调和现有 `tauri-plugin-dialog`。审批与撤权复用现有 Turn、租约和中断句柄。接管复用 `PreviewControlTarget` 绑定复核与原生释放记录。Windows 不注册 WDIO 命令插件，macOS 仍用原驱动。只在测试环境生成 Windows Tauri 归档，生产目录沿用既有目标矩阵。

- P20 使用本地 Playwright 的独立 BrowserContext、route 和 routeWebSocket，以及锁定的 ws 8.23.0。沿用 Orca 的主进程持有运行时资源、T3 Code 将平台安装与失败处理分开的做法和 Zed 的平台适配边界，取舍见下表。WSL 调用只接受显式的专用发行版，不发现个人 Docker 上下文。
- P21 使用项目原有 Tauri 和 WDIO 接口。Cargo 锁中的 tauri-plugin-wdio-webdriver 从 1.3.0 更新至 1.5.1，以通过本机 Windows 构建。此项共享依赖变更仍需 macOS 回归。测试应用只在专用特性下构建，由 .taurignore 排除。

- P21 沿用锁定的 `@trycua/cua-driver` 0.28.2。对照其 `dist/native/cua_driver_sdk.d.ts` 的 `createPrivateWorker`、`metadata`、`callTool` 与 `shutdown`，由 Host 嵌入启动脚本。原共享管道测试作为反例保留。Windows 指示器只负责显示与失联报告。
- P20 复用仓库的 `process-supervisor`、`service-runtime/process-group`、`node-operations/writer-lease` 和 `publication`。HTTP 编解码交给 Node。无网桥、挂载和命名空间约束通过本机 Docker 29.1.3 试验核验。此轮没有引入新上游源码。

## Orca · Node 与桌面主进程

固定 `stablyai/orca@75a98f942fd0c7797bf4111f48bc92f949ff510f`。

| 查阅路径 | 观察到的做法 | Sdable 取舍 |
|---|---|---|
| [process-host](https://github.com/stablyai/orca/blob/75a98f942fd0c7797bf4111f48bc92f949ff510f/src/packages/process-host/README.md) → [进程树入口](https://github.com/stablyai/orca/blob/75a98f942fd0c7797bf4111f48bc92f949ff510f/src/packages/process-host/src/process-tree-termination.ts) → [Windows 收尾](https://github.com/stablyai/orca/blob/75a98f942fd0c7797bf4111f48bc92f949ff510f/src/packages/process-host/src/windows-tree-kill.ts) | 共用执行包，调用者提供策略。按子进程对象复用在途停止请求，根进程已经退出时避免凭旧 PID 再杀 | P09、P10。Rust Host 作为 Sdable 唯一资源所有者。TS 通过票据查询和停止，避免两边分别清理 |
| [关闭调用者](https://github.com/stablyai/orca/blob/75a98f942fd0c7797bf4111f48bc92f949ff510f/src/main/provider-process/provider-process-teardown.ts) 和 [Windows 测试](https://github.com/stablyai/orca/blob/75a98f942fd0c7797bf4111f48bc92f949ff510f/src/packages/process-host/src/windows-tree-kill.test.ts#L39-L90) | 区分信号送达与后代已退出，覆盖等待超时后再次加入原操作 | 重复取消、正常退出和强制退出要共用观察。短等待超时不可让新的请求接管旧身份 |
| [Windows 工作树删除](https://github.com/stablyai/orca/blob/75a98f942fd0c7797bf4111f48bc92f949ff510f/src/main/git/worktrees/removal/windows-worktree-removal.ts) 与 [残留识别](https://github.com/stablyai/orca/blob/75a98f942fd0c7797bf4111f48bc92f949ff510f/src/main/workspaces/removal/worktree-removal-leftover.ts) | 本机 Windows 与 WSL 路径分开，破坏性操作前重新验证 Git 与磁盘，拒绝替换后的 checkout | P08、B02。复用场景，保留 Sdable 的目录与注册项两份身份及恢复阶段。旧回执不能授权新的同名目录 |
| [跨平台路径](https://github.com/stablyai/orca/blob/75a98f942fd0c7797bf4111f48bc92f949ff510f/src/shared/file-access/cross-platform-path.ts) | 区分 Windows、UNC、WSL 与 POSIX 路径，按来源解释 | P06。显示、比较、授权三种用途分离，禁止全局小写或用字符串归一化替代文件身份 |
| [边界检查](https://github.com/stablyai/orca/blob/75a98f942fd0c7797bf4111f48bc92f949ff510f/config/scripts/static-analysis/process-boundaries/check-process-host-imports.mjs) | 集中检查进程包公开入口与绕过调用 | P02。沿用 Sdable 的作用域和反例，按模块收紧，避免引入逐文件豁免清单 |

### 对照实现后的复查

从最初方案到实际落地，最需要复用的是上表里的责任划分和失败时的行为。以下差异可用代码和反例复查。

| 检查点 | 实现时发生的偏移 | 本轮处理和验证入口 |
|---|---|---|
| 启动与退出 | 临时工作树、Tilt 和 Web 各自拼接 Job 守护进程，部分失败路径在准入锁内等待。Windows 重建命令还会丢掉清空环境的设置 | [进程入口](../../../apps/desktop/host/src/control_plane/process/launch.rs) 集中 Job 保活、持久服务启动和失败回收。保留原始命令。登记失败后限时回收，无法确认退出的子进程保留原句柄。用 [依赖检查](../../../quality/checks/rust-boundary.ts) 约束宿主直接调用原生启动方法 |
| 停止后再等待 | 一次等待超时会丢掉正在退出的成员清单 | [Windows 监管器](../../../crates/process-supervisor/src/windows.rs) 保留成员及创建时间。持久服务由常驻进程执行停止并等待退出，重开 Job 后的请求仍等待同一次停止。[原生测试](../../../crates/process-supervisor/tests/windows.rs) 包含只读查询拒绝强停、请求强停、零等待预算和重新打开 Job 后再次等待 |
| 删除授权 | 只核对根目录身份会漏掉原地重绑、分支改变和预扫描期间新出现的锁 | [Windows 删除入口](../../../crates/worktree-git/src/windows_worker.rs) 在预扫描后重查登记、锁和分支，持有元数据文件句柄。绑定目标时拒绝 WSL 共享路径。共享层决定是否允许丢弃冲突 rebase，即使 HEAD 已重新指回目标分支，也要核对 rebase 的原分支和原提交。共享层传递本次获准的 HEAD 和操作状态。原生层只复核是否变化。[真实宿主测试](../../../crates/worktree-git/tests/desktop_worker.rs) 核对拒绝后仍保留文件。这里没有对整个仓库加事务锁 |
| 支持范围 | 将静态网页、离线桥接、无签名安装通过外推到全功能会高估双端覆盖 | [逐项证据](remaining.md) 分开记录本机 Web、强隔离和原生输入。实际认证、硬件、签名更新和真实共享卷仍需单独证明 |

**保留的差异**。Sdable 在允许业务进程执行前需要先持久化归属，宿主重启后还要找到原有服务。Windows 使用挂起启动、Job 和回执，macOS 沿用进程组与启动门。直接照搬 Orca 依赖当前子进程对象的停止方式，无法独立满足这两条要求。业务调用方决定何时允许执行、何时升级到强停，系统层负责执行和观察。受管 Git 在删除后继续用 Git 自身复核并完成注册清理。

**后续评审规则**。每个功能或修复先定义两端共用的成功、失败与恢复场景，平台适配只解决原生差异。修改进程入口时要补登记失败、超时后重试和旧票据反例。涉及删除要覆盖同名替换和原地重绑。新增无法在一端执行的能力必须列出明确拒绝行为和实际放行条件。共同用例清单只能证明列入清单的路径。

## Zed · Rust 平台组合与测试替身

固定 `zed-industries/zed@61d40031a8a0ff4e5ed3cdecdcdc406c4a4336c5`。

| 查阅路径 | 观察到的做法 | Sdable 取舍 |
|---|---|---|
| [Zed 锁定的 GPUI](https://github.com/zed-industries/zed/blob/61d40031a8a0ff4e5ed3cdecdcdc406c4a4336c5/Cargo.toml#L508-L510) → [平台构造入口](https://github.com/zed-industries/gpui/blob/ae352876787d0f3ec39592b7ba8fc6186eb4700e/crates/gpui_platform/src/gpui_platform.rs) | 依赖方通过构造入口拿到当前后端 | P01、P15。保留 Tauri，在每个能力自己的入口选择后端，避免 UI 功能散布条件编译 |
| [Fs 契约](https://github.com/zed-industries/zed/blob/61d40031a8a0ff4e5ed3cdecdcdc406c4a4336c5/crates/fs/src/fs.rs#L104) → [RealFs](https://github.com/zed-industries/zed/blob/61d40031a8a0ff4e5ed3cdecdcdc406c4a4336c5/crates/fs/src/fs.rs#L840) 与 [FakeFs](https://github.com/zed-industries/zed/blob/61d40031a8a0ff4e5ed3cdecdcdc406c4a4336c5/crates/fs/src/fs.rs#L3248) | 同一接口可以替换真实磁盘与可控实现 | P06、P07。只抽取需要差异处理的操作。用替身稳定重现分支，用真盘证明独占、替换和崩溃恢复 |
| [进程实现与限制](https://github.com/zed-industries/zed/blob/61d40031a8a0ff4e5ed3cdecdcdc406c4a4336c5/crates/util/src/process.rs#L5-L100) → [Windows 回归测试](https://github.com/zed-industries/zed/blob/61d40031a8a0ff4e5ed3cdecdcdc406c4a4336c5/crates/util/src/process.rs#L242-L389) | Unix 使用进程组，Windows 使用 Job。测试覆盖失去监管、直接子进程先退、kill 与 drop。实现明确记录先启动后登记的时间窗 | P09、B01。可复用状态和用例。Sdable 正常关闭需遵守已有授权顺序，不能照搬最后句柄释放即终止的策略。先用现有启动门解决，失败才研究其他机制 |

许可按源文件和组件记录。Orca [仓库许可](https://github.com/stablyai/orca/blob/75a98f942fd0c7797bf4111f48bc92f949ff510f/LICENSE) 是 MIT，Zed [util](https://github.com/zed-industries/zed/blob/61d40031a8a0ff4e5ed3cdecdcdc406c4a4336c5/crates/util/Cargo.toml#L6) 与 [fs](https://github.com/zed-industries/zed/blob/61d40031a8a0ff4e5ed3cdecdcdc406c4a4336c5/crates/fs/Cargo.toml#L6) 分别声明 Apache-2.0 和 GPL-3.0-or-later。这里对 fs 只参考职责分工。后续引入实现前逐项核对来源、依赖许可、改动和随包声明。

## 本轮复用核对

| 来源 | 复用点 | 项目内的落点与限制 |
|---|---|---|
| [Orca 的 Git Bash 选择](https://github.com/stablyai/orca/blob/3a29c7d44df0145219b3f00d7da5841bf7a09ecc/src/main/pty/shell-startup/git-bash-shell-override.ts#L11-L21) | 在创建进程的边界选择 shell，允许对平台选择做独立测试 | [服务命令](../../../packages/service-runtime/src/shell.ts)由 Web 和 Tauri 共用。项目脚本保留 POSIX 语义，启动程序传原生参数，构建时复用 [buildCommand](../../../tooling/build/src/package-manager.ts) |
| [T3 Code 更新控制](https://github.com/pingdotgg/t3code/blob/cc5d6e613c2d91f64993571bc1a32c112c942278/apps/desktop/src/updates/DesktopUpdates.ts#L381)和[恢复测试](https://github.com/pingdotgg/t3code/blob/cc5d6e613c2d91f64993571bc1a32c112c942278/apps/desktop/src/updates/DesktopUpdates.test.ts#L742) | 将更新策略、平台安装行为和失败处理分开 | 复用既有[候选校验](../../../tooling/build/src/release/update-assets.ts)、Tauri 验签、草稿和留存重试。签名通过只证明物料，安装后的恢复仍需真实客户端 |
| [Zed 进程组实现](https://github.com/zed-industries/zed/blob/61d40031a8a0ff4e5ed3cdecdcdc406c4a4336c5/crates/util/src/process.rs#L5-L13) | 原生进程归属由一个模块维护 | Web 监听和原生窗口复用已有 [Job](../../../crates/process-supervisor/src/windows/ownership.rs) 与 Host 票据。Windows 保留登记后放行，不再额外维护 PID 表 |
| [CUA 0.28.2 管道服务](https://github.com/trycua/cua/blob/cua-driver-rs-v0.28.2/libs/cua-driver/rust/crates/cua-driver/src/serve.rs#L1703-L1799) | 使用驱动已有的嵌入模式与 Host 归属 | 在同一条已核对服务进程的管道上查询 [authorization_status](https://github.com/trycua/cua/blob/cua-driver-rs-v0.28.2/libs/cua-driver/rust/crates/cua-driver/src/serve.rs#L837-L858)，要求驱动识别嵌入式 Host。不由此授予 Worker 输入权限。Windows 往返与退出已实测，独占授权与指示器仍待验收 |
| [CUA 0.28.2 窗口资源匹配](https://github.com/trycua/cua/blob/cua-driver-rs-v0.28.2/libs/cua-driver/rust/crates/cua-driver-core/src/session_manifest.rs#L292-L312) | 窗口规则和应用规则可分别满足授权 | Windows 只列入一个精确窗口，移除应用级和全窗口授权。换目标时结束原驱动，在 Host 重新核对 Job 和窗口 |
