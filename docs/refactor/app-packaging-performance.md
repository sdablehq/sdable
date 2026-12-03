# App 打包性能记录（2026-09-27）

本次优化把源码未变化时的 `pnpm package:app` 平均耗时从 **111.35 秒降至 17.03 秒**，减少 **84.7%**，每次节省约 **94.32 秒**。收益来自消除生成资源时间戳引起的无效 Rust 重编译，以及重复的资源准备。实际业务源码变更仍由 Cargo、Vite 和 TypeScript 正常处理。

这是内部工程记录。可复算数据见 [测量 JSON](app-packaging-benchmark-2026-09-27.json)。

后续真实源码改动的打包优化与计时见 [Rust 迭代记录](app-rust-iteration-performance.md)。两轮分别测量无变化与有变化的输入，不应混用加速比例。

## 测量口径

基线为 `134290214d41164b8560dcf2504b7e2daddce1f6`，实施分支为 `codex/app-packaging-cache`。三位 `gpt-6-sol` 子代理分别负责构建入口、资源输出、前端输出；主代理统一集成、验证和计时。

- 环境：Apple M1 Pro、macOS 27.0、Node 24.15.0、pnpm 11.5.0、Rust/Cargo 1.97.1、Tauri CLI 2.11.4、Vite 8.2.0，目标 `aarch64-apple-darwin`。
- 在独立 worktree 中用 APFS 克隆现有依赖、Cargo target 和运行资源，避免共享可变构建目录。先完成路径迁移预热，再测优化前后各两次。
- 比较样本都执行原命令 `pnpm package:app`，使用默认 release profile，保留类型校验、资源准备、Tauri 打包及包检查。测量时没有本任务的并行构建或测试。
- 总时间用 Python `time.perf_counter()` 包住完整子进程；Rust/Vite 时间来自其自身日志。阶段时间可能重叠，不能直接相加。
- 这组结果是本机两次暖缓存重复打包样本，包含系统负载波动；不代表冷缓存、修改 Rust 业务代码后的耗时、其他机器或 CI 的加速比例。

| 样本 | 总耗时 | Cargo release 阶段 | Vite 构建 |
| --- | ---: | ---: | ---: |
| 优化前，第 1 次 | 113.73 s | 98.00 s | 1.010 s |
| 优化前，第 2 次 | 108.98 s | 94.00 s | 0.910 s |
| 优化后，第 1 次 | 16.73 s | 0.47 s | 1.090 s |
| 优化后，第 2 次 | 17.34 s | 0.46 s | 1.220 s |
| 平均 | **111.35 → 17.03 s** | **96.00 → 0.465 s** | — |

单独记录、未纳入均值的样本：原工作区参考运行 111.02 秒；独立 worktree 路径迁移预热 172.52 秒；优化首次构建 110.30 秒。首次构建更新了 staging 输入和资源，仍产生必要的 Rust 编译。严格失败之后，以 `SDABLE_CARGO_TIMINGS=1` 验证恢复和官方计时报告的运行耗时 11.55 秒，也不纳入对比。

完整命令输出、纳秒时间戳快照、资源对照和运行结果保留在本 worktree 的 `.test-results/app-packaging-benchmark-20260927/`，该目录属于本地忽略产物。上面的 JSON 将关键数据保留在 Git 中。所有测量发生在本次 commit 前；JSON 明确标记了优化后样本使用未提交的实施文件。

## 根因与改动边界

优化前，包装入口先准备 Tilt/OpenSpec/notices，Tauri 的 `beforeBuildCommand` 又通过 `pnpm build` 重复准备。各独立 Node 进程还会分别要求 Cargo 检查 writer-lock helper。

更大的问题是每次 notices 重建目录、esbuild 写回 MCP 文件、Vite 清空并重建 `dist`，即便内容完全一样也会改变时间戳。Cargo 的 `rerun-if-changed` 按 mtime 判断变化，目录输入会扫描其内容；这是其[官方变更检测语义](https://doc.rust-lang.org/cargo/reference/build-scripts.html#rerun-if-changed)。本机锁定的 `tauri-codegen 2.6.3` 在 `embedded_assets.rs` 中还用 `include_bytes!` 将原始前端文件登记为编译依赖。优化前两次二进制完全相同，却均重新编译 `sdable-desktop`，和这一调用链吻合。

本次在生成输出的所属边界处理原因：

1. `package-tauri.mjs` 统一通过 Tauri 原有构建 hook 准备资源，取消外层重复 stage。共同入口同进程调用各 stage，复用已有 writer-lock helper 的进程内缓存；独立前端进程仍会正常验证自己的 helper。
2. MCP Host 每次仍运行 esbuild，只有生成字节变化才原子写回。notices 每次仍完整枚举并校验依赖，在临时树生成后按内容同步，最后发布 index。
3. 前端通过 [Vite 官方 JavaScript build API](https://vite.dev/guide/api-javascript.html#build) 运行真实生产构建，保留项目配置和 public assets，随后将临时树按内容同步到固定 `dist`。真实配置的完整产物对照和 API/CLI fixture 对照均通过。
4. 内容相同的文件不触碰；变化、缺失、损坏的文件更新，过期文件删除，文件与目录改型得到处理。同步复用 `build-cache.mjs`、现有 OS writer lease 和 `publication.mjs`，不维护业务模块清单或第二套 Cargo 依赖图。

同步采用逐文件原子发布。Vite 生成失败时保留此前 `dist`；同步中途失败会阻断后续打包，重试重新生成并完成校正。它不声称整棵目录具备事务提交语义。源/目标树中的符号链接和特殊文件被拒绝；当前实际产物均为常规文件。

这些都是构建基础设施层的处理，一般业务新增页面、模块或工具不会要求同步修改打包规则。未来升级构建工具、引入输出依赖绝对 outDir 的插件、添加特殊文件类型或改变资源产物约定时，需要重新核对这一边界。

## 产物和失败语义

全部前后成功样本的 App 可执行文件 SHA-256 相同：

`732e59ca9ea042cdfde014d1454b4151711351e1e611d480e5a70a5c264336da`

- `dist` 的 48 个文件、MCP Host 及 notices 的 1,230 个实际文件，内容和权限与基线一致。
- notices 唯一删除项是旧实现嵌套 index lease 产生的 `index.json.lock`。新的写入沿用整个 notice 输出的既有 `.stage` lease，因此这个旧锁文件已无写入方，随过期条目清理。
- 两次优化后打包期间，上述共 1,279 个文件的字节、权限和纳秒级 mtime 全部保持不变。Cargo release 阶段没有 `Compiling sdable-desktop`。
- 每次成功打包均通过 Tauri 资源和 16 个存储格式检查。

当前依赖清单有基线已有的 `missingTexts=1`，普通本地打包允许记录这个缺口。真实执行 `SDABLE_RELEASE_NOTICES=1 pnpm package:app` 时，缺口仍阻断 App release 编译和包检查，已有二进制保持原摘要；随后普通打包可恢复成功。

严格失败的外层退出码有明确变化：直接 notices CLI 和资源入口仍返回 `2`；走标准 Tauri `beforeBuildCommand` 后，Tauri 将错误归一为外层 `1`。依赖精确退出码 `2` 的外部调用方需要注意；非零阻断语义保留。普通 setup/dev/build 不因 `SDABLE_RELEASE_NOTICES` 直接变成严格发布检查，内部标记只由包装入口根据发布意图设置。

## 验证与治理

| 验证 | 结果 |
| --- | --- |
| `pnpm check -- catalog` | 44 项通过，含真实 Vite fixture、资源重复构建、变化/缺失/损坏修复、旧项清理、失败和重试 |
| `pnpm check -- agent-brand` | 11 项通过 |
| `pnpm check -- release-framework` | 26 项通过，版本/影响归属和 79 个写入边界通过 |
| `pnpm check -- source-size` | 4 项通过，源码规模门禁通过 |
| Current OpenSpec strict validate | 33/33 通过 |
| Scenario coverage preflight | 1,492 个 Scenario、46 个 Test Definition 的登记有效；不代表执行了所有产品场景 |
| 完整 App 打包 | 基线、预热、优化后两次及恢复样本均通过 |
| 严格声明失败 | 真实缺口拒绝、未开始 App release 编译/包检查、已有 App 二进制保留 |

复用 Current `preview-runtime` 中“启动工具由 SDable 受管供应 / SDable 自身 Setup 准备完整应用资源”，并把构建测试登记到该 Scenario；工程检查遵循 `release-verification` 中“工程检查没有产品 Scenario”。相关 active Change `unify-managed-process-execution` 将这些脚本列为外部工程工具。本次为产品行为不变的工程重构，不新增产品 delta 或改写 Current，发布脚本退出码差异在上文单独记录。

发布门禁另发现基线的 `scripts/stage-preview-tauri.mjs` 中复制 `sdable-icon.png` 的写入点漏登。已确认该文件与基线相同，写入在既有 staging lease 和所有权范围内；本次只补登记其 digest。发布影响标记按既有规则覆盖 App/Web Preview/Tauri Preview，共用脚本的影响归属不等于已经重新构建和验收全部 Preview 产物。

尚未进行 DMG 实物构建、清空缓存后的构建、修改真实 Rust/前端业务源码后的整包性能测量、安装运行或原生 UI 验收。包装入口的 app/dmg/default 选择和错误传播已有 fixture 覆盖。本记录不代表 Human Accept 或发布。

## 后续使用

日常继续执行：

```sh
pnpm package:app
```

资源阶段、Tauri 总段及包检查都会输出 `[build timing]`。需要 Cargo 原生详细报告时执行：

```sh
SDABLE_CARGO_TIMINGS=1 pnpm package:app
```

本次已验证生成 `target/cargo-timings/cargo-timing.html`；该能力来自 Cargo 稳定的 [`--timings`](https://doc.rust-lang.org/cargo/reference/timings.html)。下次比较应固定机器、工具链、缓存状态和变更类型，各自预热后用完整命令连续计时，分别记录无源码变更、前端变更和 Rust 变更，避免把它们混成一个加速比例。
