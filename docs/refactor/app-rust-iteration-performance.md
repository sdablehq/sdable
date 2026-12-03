# Rust 源码迭代后的 App 打包性能（2026-09-27）

本轮针对小范围源码变化后的完整 `pnpm package:app`，在普通本地 release 打包中启用 Cargo 原生增量编译，并取消桌面库没有消费者的 `staticlib`、`cdylib` 产物。实测 Host 改动约 **104.1 → 52.2 秒**，Core 改动约 **133.1 → 37.7 秒**，前端改动约 **91.0 → 56.9 秒**。这些是单机配对样本，部分受其他任务的 Rust 编译干扰，不是固定加速保证。

这是内部工程记录。可复算数据见 [测量 JSON](app-rust-iteration-benchmark-2026-09-27.json)。[第一轮记录](app-packaging-performance.md)解决无源码变化时的无效重编译；本轮在其基础上处理真实输入变化后的编译成本，两轮数据不混算。

## 结果与口径

基线为 `4e9bd85ab9c07e3300a3d144c86cce2f38b40c91`，已包含第一轮输出稳定化。实施使用独立 worktree，分支为 `codex/app-rust-incremental`。三位 `gpt-6-sol` 子代理负责包装配置、产物消费者审计和独立复核；主代理串行执行计时、验证和集成。

环境为 Apple M1 Pro（10 个逻辑核、10 个物理核）、macOS 27.0（26A428）、Node 24.15.0、pnpm 11.5.0、Rust/Cargo 1.97.1、Tauri CLI 2.11.4、Vite 8.2.0，目标 `aarch64-apple-darwin`。

| 源码变化 | 优化前整包 | 优化后整包 | Cargo 阶段前 → 后 | 外部 Rust 编译观测 |
| --- | ---: | ---: | ---: | --- |
| Host 窄范围实现变化 | 104.09 s | 52.19 s | 90.00 → 40.13 s | 前后均有；不能精确归因加速比例 |
| Core 窄范围实现变化 | 133.11 s | 37.68 s | 112.00 → 20.07 s | 前无，后 2/19 个采样点有 |
| 前端文案变化 | 91.00 s | 56.89 s | 78.00 → 43.92 s | 前后均未发现外部 rustc |

表中比较的是 **仅 rlib + release incremental 的组合**。另一个 Host 样本是 120.86 → 52.50 秒，但基线 55/58 个采样点存在外部编译，因此不作为主要 Host 参考。仅删除多余库产物的 Host 对照为 104.09 → 94.88 秒；它同样有负载干扰，仅供探索，不能据此分解两个改动各自的准确收益。

- Python `time.perf_counter()` 覆盖完整命令，包括资源准备、类型检查、Vite、Cargo、Tauri bundler 和最终包检查。额外的探针核对不计入命令时间。
- 每个方案先把三处测试字串设为 variant 1 并完整预热，然后依次变为 Host 2、Core 2、frontend 2、Host 3，保留上一步其他字串。配对样本的三份源文件 SHA-256 与测量程序 SHA-256 完全相同。
- 比对十份构建配置摘要，差异只允许出现在 `src-tauri/Cargo.toml` 和 `scripts/package-tauri.mjs`。现有依赖产物保留；没有用空 target 冒充普通迭代。
- 每 2 秒按进程父子关系采样本任务以外的 rustc，覆盖各样本 98% 以上的时间。没有发现外部 rustc 不等于排除了所有系统负载。
- 每项主要对比仅有一个匹配样本，不计算统计置信区间。各阶段时间有嵌套和重叠，不能直接相加；Cargo 日志时间经过取整。
- 中断前的旧样本和用户中止的未完成样本已在 JSON 单独列出，不进入配对结果。所有测量发生在本轮 commit 之前。

原始日志、逐次结果、测量程序、负载采样和探针原文保存在 worktree 的 `.test-results/app-rust-iteration-20260927/`，属于本地忽略产物。JSON 将关键结果、源文件与配置摘要、验证状态和负载信息纳入 Git。

## 根因与实现责任

第一轮之后，输入不变时 Cargo 已能复用产物。实际 Host/Core 代码变化仍触发 release 优化与链接；前端字节变化会更新 Tauri 内嵌资产，进而触发桌面 crate 编译。因此目标输入变化时仍慢，不能继续靠稳定时间戳消除必要的工作。

最小责任边界是 App 构建配置：包装入口决定普通本地打包默认值，Cargo/rustc 继续拥有依赖图、增量缓存、失效判断与编译调度。实现沿用成熟的 [Cargo incremental](https://doc.rust-lang.org/cargo/reference/profiles.html#incremental) 和 [crate-type 配置](https://doc.rust-lang.org/cargo/reference/cargo-targets.html#the-crate-type-field)，没有新增缓存服务或业务源码清单。

### 普通本地打包启用增量编译

`scripts/package-tauri.mjs` 在普通本地打包时设置 `CARGO_PROFILE_RELEASE_INCREMENTAL=true`，并显式保留 `CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16`。有效 rustc 参数已经观测到 Core 和 Host 均为 `opt-level=3`、`codegen-units=16`，并写入原生 incremental 目录。

显式保留 16 是因为 Cargo 的 [codegen-units 默认值](https://doc.rust-lang.org/cargo/reference/profiles.html#codegen-units)在启用增量时从 16 变为 256；本轮保持现有 release 优化级别和 codegen 数量，没有通过降低优化级别换时间，也不声称二进制字节或运行性能必然相同。

配置边界：

- `CI` 的非空值（去空格、忽略大小写后排除 `0`、`false`）或 `SDABLE_RELEASE_NOTICES=1` 时，不注入上述本地默认值。
- 任意 `CARGO_PROFILE_RELEASE_INCREMENTAL`、`CARGO_BUILD_INCREMENTAL`、`CARGO_INCREMENTAL` 环境变量已存在时，包装层保留用户的整组原生配置；显式 `CARGO_PROFILE_RELEASE_CODEGEN_UNITS` 也被保留。
- “不注入”不等于强制关闭用户或 Cargo 配置启用的增量。Cargo 自身的配置优先级仍适用；需要改变包装默认策略时可使用上述原生环境变量。
- `package`、`package:app`、`package:dmg` 继续使用同一包装入口。输出位置、严格声明检查、失败阻断和 bundler 选择保持原有约定。

### 删除没有消费者的库产物

`src-tauri/Cargo.toml` 的库类型从 `staticlib`、`cdylib`、`rlib` 收敛为 `rlib`。仓库当前桌面入口 `src-tauri/src/main.rs` 通过 Rust API 调用该库；没有发现依赖 `.a`、`.dylib`、FFI 或移动目标的消费者。Preview Tauri integration 只依赖 Core。图标中包含移动平台文件不构成移动目标。

[Cargo metadata](https://doc.rust-lang.org/cargo/commands/cargo-metadata.html) 已确认库为 rlib、桌面二进制仍在且可测试，实测 rustc 的 Host crate 类型只有 rlib。现存 target 中的历史 `.a`、`.dylib` 缓存不是新消费者，也不会被纳入 App。若将来真的引入 [Tauri 移动目标](https://v2.tauri.app/start/project-structure/)，应重新声明该目标需要的库类型。

这两项改动通常不需要随业务页面、模块或 Rust 函数变化而维护。需要复核的事件是构建工具升级、发布策略变化或新产物消费者出现。

## 并发编译是否还能提速

Cargo 已默认按[逻辑 CPU 数量调度编译任务](https://doc.rust-lang.org/cargo/reference/config.html#buildjobs)，本机未发现 `jobs` 覆盖，默认上限为 10。Cargo 与 rustc 通过 [jobserver](https://doc.rust-lang.org/cargo/reference/build-scripts.html#jobserver)协调资源，codegen units 也允许 crate 内部并行。采样曾观测到 rustc 约 640% CPU，即约 6 个核的占用。

官方 Cargo timing 中，本轮迁移预热的 Core 编译区间为 35.07–83.42 秒，Host 库为 73.34–162.17 秒，重叠约 10 秒，说明流水编译已在工作。这是预热样本的证据，不能当成全部后续迭代的关键路径分解。

因此，本轮先减少编译工作和重复产物；没有盲目增大 `-j`。更高的 codegen units 可能缩短部分编译，也可能影响生成代码性能，需另作对照。没有引入 nightly 编译器并行选项、替代 linker 或为并行而拆业务 crate。

## 首次成本与无变化复查

| 运行 | 完整命令 | Cargo 阶段 | 用途 |
| --- | ---: | ---: | --- |
| 原配置配对预热 | 145.47 s | 123.00 s | 统一初始探针输入 |
| 仅 rlib 预热 | 126.22 s | 112.00 s | 重建改变库类型的产物 |
| rlib + incremental 首次预热 | 180.64 s | 163.00 s | 迁移配置指纹并建立增量缓存 |
| 还原全部探针后的构建 | 68.70 s | 49.61 s | 恢复真实源码产物 |
| 随后第一次无源码变化打包 | 17.78 s | 6.19 s | 出现一次桌面 crate 编译 |
| 指纹诊断下再次无变化打包 | 16.36 s | 0.58 s | 未编译桌面 crate，无 dirty/stale 指纹日志 |

首次预热不是全新冷构建。启用增量后会改变 Cargo 指纹并建立缓存，本次首次运行比之后的迭代慢。测量结束时 `target/release/incremental` 约占 1.3 GiB，不代表整个 target 的体积。切换 profile 或覆盖环境变量也可能触发必要的重编。

第一次无变化复查中的一次重编原因尚未确认；后续指纹诊断与失败恢复后的正常打包均未持续重编。本记录保留这个差异，没有把第一次的 Cargo 6.19 秒写成 0.58 秒。两次无变化打包的 App 二进制摘要相同。

## 产物、失败与恢复验证

临时探针分别改变 Host 的 CLI 错误字串、Core 的只读 inspect finding 字串，以及 ProjectLibrary 使用的前端加载文案。所有探针均已还原，不进入提交。

- Host：直接执行本轮 App 二进制的存储 CLI，核对退出码与确切错误字串。
- Core：对隔离目录中的 `projects.json` 目录执行只读 inspect，核对 finding。夹具目录条目始终仅有 `projects.json`，不访问用户 AppData。
- 前端：确认唯一 dist JS 包含本轮文案，旧 marker 不存在；Tauri codegen 资产解压后与 dist 字节完全相同，完整压缩字节存在于本轮 Mach-O 中。
- App 内二进制与 Cargo 输出完全相同；每次成功打包均执行资源及 16 个存储格式检查。这证明这些测试输入进入了真实包，不代表任意 Rust 改动都具备相同增量复用率。
- 在隔离 worktree 的 main.rs 临时引入 `compile_error!` 后，真实包装返回非零、不执行包检查、保留此前 App；还原源文件后恢复成功。
- 基线已有 `missingTexts=1`。严格声明命令继续在构建 hook 中拒绝、未开始 App release 编译或包检查、保留此前 App；随后普通打包恢复成功。没有通过此次优化豁免发布门禁。

最终正常 App 二进制 SHA-256：

`43b9da1f43f19e4200e437aff6e6bea2cd7e6194b0c6f07f8e7d57dca978d762`

## 验证与治理

| 验证 | 结果 |
| --- | --- |
| 包装入口子进程 fixture | 5 项通过，含本地/CI/严格发布/原生覆盖、选包、计时和失败传播 |
| `pnpm check -- catalog` | 45 项通过，包含上述 5 项及生成资源、Vite、失败恢复合约 |
| `pnpm check -- release-framework` | 26 项通过；3 个发布单元与 79 个存储写入边界通过 |
| `pnpm check -- source-size` | 4 项通过，源码规模门禁通过 |
| Rust 库存储维护回归 | 6 项通过；`--lib storage_maintenance::tests --no-default-features --locked --offline` |
| Current OpenSpec strict validate | 33/33 通过 |
| Scenario coverage preflight | 1,492 个 Scenario、46 个 Test Definition 的登记有效；未宣称全部场景执行 |
| 实际 App 打包和探针 | 所有纳入比较的样本验证通过；真实编译失败、严格发布拒绝与两种恢复均符合预期 |

复用 Current `preview-runtime` 的“启动工具由 SDable 受管供应 / SDable 自身 Setup 准备完整应用资源”，以及 `release-verification` 的“工程检查没有产品 Scenario”。相关 active Change `unify-managed-process-execution` 把这些脚本列为外部工程工具。实现、既有 coverage 绑定和实际资源检查维持同一准备边界；本次是产品行为不变的构建工程优化，不新增产品 delta、不改写 Current，也不推断 Human Accept。

发布影响按现有规则登记 App、Web Preview、Tauri Preview 三个单元；脚本的归属范围不等于重新验收了全部 Preview 产物。未覆盖 DMG 实物构建、真正冷构建、原生 GUI 全流程、跨机器收益或 App 运行性能。未安装覆盖用户正在运行的 App。

## 使用

合入后仍运行 `pnpm package:app`；普通本地打包自动采用上述默认值。需要官方阶段报告时运行 `SDABLE_CARGO_TIMINGS=1 pnpm package:app`。首次运行允许完成缓存建立，再用相同类别的源码变化比较迭代时间。
