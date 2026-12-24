# 参考实现与复用边界

按 [ADR-0002](../../../docs/adr/ADR-0002-engineering-principles.md) 从调用、失败路径和测试取证。以下为固定快照的源码审查，未运行上游产品，未引入其源码。P、B 编号见 [实施清单](tasks.md)。

## Orca · Node 与桌面主进程

固定 `stablyai/orca@75a98f942fd0c7797bf4111f48bc92f949ff510f`。

| 查阅路径 | 观察到的做法 | Sdable 取舍 |
|---|---|---|
| [process-host](https://github.com/stablyai/orca/blob/75a98f942fd0c7797bf4111f48bc92f949ff510f/src/packages/process-host/README.md) → [进程树入口](https://github.com/stablyai/orca/blob/75a98f942fd0c7797bf4111f48bc92f949ff510f/src/packages/process-host/src/process-tree-termination.ts) → [Windows 收尾](https://github.com/stablyai/orca/blob/75a98f942fd0c7797bf4111f48bc92f949ff510f/src/packages/process-host/src/windows-tree-kill.ts) | 共用执行包，调用者提供策略。按子进程对象复用在途停止请求，根进程已经退出时避免凭旧 PID 再杀 | P09、P10。Rust Host 作为 Sdable 唯一资源所有者。TS 通过票据查询和停止，避免两边分别清理 |
| [关闭调用者](https://github.com/stablyai/orca/blob/75a98f942fd0c7797bf4111f48bc92f949ff510f/src/main/provider-process/provider-process-teardown.ts) 和 [Windows 测试](https://github.com/stablyai/orca/blob/75a98f942fd0c7797bf4111f48bc92f949ff510f/src/packages/process-host/src/windows-tree-kill.test.ts#L39-L90) | 区分信号送达与后代已退出，覆盖等待超时后再次加入原操作 | 重复取消、正常退出和强制退出要共用观察。短等待超时不可让新的请求接管旧身份 |
| [Windows 工作树删除](https://github.com/stablyai/orca/blob/75a98f942fd0c7797bf4111f48bc92f949ff510f/src/main/git/worktrees/removal/windows-worktree-removal.ts) 与 [残留识别](https://github.com/stablyai/orca/blob/75a98f942fd0c7797bf4111f48bc92f949ff510f/src/main/workspaces/removal/worktree-removal-leftover.ts) | 本机 Windows 与 WSL 路径分开，破坏性操作前重新验证 Git 与磁盘，拒绝替换后的 checkout | P08、B02。复用场景，保留 Sdable 的目录与注册项两份身份及恢复阶段。旧回执不能授权新的同名目录 |
| [跨平台路径](https://github.com/stablyai/orca/blob/75a98f942fd0c7797bf4111f48bc92f949ff510f/src/shared/file-access/cross-platform-path.ts) | 区分 Windows、UNC、WSL 与 POSIX 路径，按来源解释 | P06。显示、比较、授权三种用途分离，禁止全局小写或用字符串归一化替代文件身份 |
| [边界检查](https://github.com/stablyai/orca/blob/75a98f942fd0c7797bf4111f48bc92f949ff510f/config/scripts/static-analysis/process-boundaries/check-process-host-imports.mjs) | 集中检查进程包公开入口与绕过调用 | P02。沿用 Sdable 的作用域和反例，按模块收紧，避免引入逐文件豁免清单 |

## Zed · Rust 平台组合与测试替身

固定 `zed-industries/zed@61d40031a8a0ff4e5ed3cdecdcdc406c4a4336c5`。

| 查阅路径 | 观察到的做法 | Sdable 取舍 |
|---|---|---|
| [Zed 锁定的 GPUI](https://github.com/zed-industries/zed/blob/61d40031a8a0ff4e5ed3cdecdcdc406c4a4336c5/Cargo.toml#L508-L510) → [平台构造入口](https://github.com/zed-industries/gpui/blob/ae352876787d0f3ec39592b7ba8fc6186eb4700e/crates/gpui_platform/src/gpui_platform.rs) | 依赖方通过构造入口拿到当前后端 | P01、P15。保留 Tauri，在每个能力自己的入口选择后端，避免 UI 功能散布条件编译 |
| [Fs 契约](https://github.com/zed-industries/zed/blob/61d40031a8a0ff4e5ed3cdecdcdc406c4a4336c5/crates/fs/src/fs.rs#L104) → [RealFs](https://github.com/zed-industries/zed/blob/61d40031a8a0ff4e5ed3cdecdcdc406c4a4336c5/crates/fs/src/fs.rs#L840) 与 [FakeFs](https://github.com/zed-industries/zed/blob/61d40031a8a0ff4e5ed3cdecdcdc406c4a4336c5/crates/fs/src/fs.rs#L3248) | 同一接口可以替换真实磁盘与可控实现 | P06、P07。只抽取需要差异处理的操作。用替身稳定重现分支，用真盘证明独占、替换和崩溃恢复 |
| [进程实现与限制](https://github.com/zed-industries/zed/blob/61d40031a8a0ff4e5ed3cdecdcdc406c4a4336c5/crates/util/src/process.rs#L5-L100) → [Windows 回归测试](https://github.com/zed-industries/zed/blob/61d40031a8a0ff4e5ed3cdecdcdc406c4a4336c5/crates/util/src/process.rs#L242-L389) | Unix 使用进程组，Windows 使用 Job。测试覆盖失去监管、直接子进程先退、kill 与 drop。实现明确记录先启动后登记的时间窗 | P09、B01。可复用状态和用例。Sdable 正常关闭需遵守已有授权顺序，不能照搬最后句柄释放即终止的策略。先用现有启动门解决，失败才研究其他机制 |

许可按源文件和组件记录。Orca [仓库许可](https://github.com/stablyai/orca/blob/75a98f942fd0c7797bf4111f48bc92f949ff510f/LICENSE) 是 MIT，Zed [util](https://github.com/zed-industries/zed/blob/61d40031a8a0ff4e5ed3cdecdcdc406c4a4336c5/crates/util/Cargo.toml#L6) 与 [fs](https://github.com/zed-industries/zed/blob/61d40031a8a0ff4e5ed3cdecdcdc406c4a4336c5/crates/fs/Cargo.toml#L6) 分别声明 Apache-2.0 和 GPL-3.0-or-later。这里对 fs 只参考职责分工。后续引入实现前逐项核对来源、依赖许可、改动和随包声明。
