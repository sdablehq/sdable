# 双端工程验证

基线为 `dev@2069f98cd`，独立分支 `codex/windows-macos`。本地系统为 Apple Silicon macOS。当前完成 [清单](tasks.md) 的 P01–P04 工程接线。P05–P07、P09、P10、P23、P24、B01、B02 仅完成部分调用链。

| 检查 | 实际结果 | 证明范围 |
|---|---|---|
| `pnpm check:architecture` | 通过 | 全仓受检作用域与首批平台规则 |
| `node quality/node_modules/vitest/vitest.mjs run --config quality/vitest.config.ts --project quality quality/cases/scripts/dependency-boundary.vitest.test.ts` | 10 项通过 | 初次新增反例发现带条件的 use 被漏检。修正语法访问器后重跑通过 |
| `pnpm exec tsc -b quality/tsconfig.node.json --pretty false` 和 `pnpm typecheck` | 通过 | 起初 NodeNext 不能解析会话类型依赖，补全 sessionMessage.ts 和 structuredInput.ts 中两处类型导入后缀。无运行时行为改动 |
| `cargo test --locked --offline -p node-runtime-probe -p agent-transport -p process-control -p preview-integration-protocol -p writer-lock -p native-filesystem -p process-supervisor` | 21 项通过 | Node 7，传输 4，取消 1，预览协议 1，写锁 2，文件 4，进程 2。新建的 4 个 Node 共同用例含注入输出，未在 Windows 启动 npm.cmd |
| `cargo test --locked --offline -p sdable-core --lib openspec::gateway` | 5 项通过 | 原有显式 CLI、隔离搜索路径、工作目录和环境约束 |
| `cargo test --locked --offline -p sdable-core --lib node_runtime` | 22 项通过 | 入口选择、恢复、超时、发现、诊断与版本处理 |
| `cargo test --offline --locked -p sdable-core --test native_storage` | 3 项通过 | macOS 实际完成创建、替换、删除及重启确认，容量检查区分空间不足和路径不存在 |
| `cargo test --offline --locked -p sdable-core --lib` | 最终默认并发运行 1,237 项通过，0 失败，1 忽略 | 含临时文件替换反例。原有生产规模数据库测量用例默认忽略，此前单独筛选的 Core 单测也计入全量 |
| Host 定向回归 | 81 项通过 | test 构建上下文，使用既有本机托管运行物料，覆盖 runtime_log、preview_capture_files、acp_process_tree 和 acp_process。含启动回滚后会话可重试的反例。未运行其他 Host 场景 |
| `cargo clippy --locked --offline -p native-filesystem -p process-supervisor --tests -- -D warnings` | 两个目标通过 | macOS 本机及增加 `--target x86_64-pc-windows-msvc` 的交叉检查 |
| Vitest 构建与发行脚本 | 4 个文件共 9 项通过 | 一次与 Host 编译争用 Cargo 锁导致超时。改用独立 Cargo 目录，重新构建写锁助手并通过原时限 |
| `node quality/checks/check-quality-boundary.ts` | 通过 | 补了基线 structured_input 单测文件所缺的测试标记。单独运行源码行数检查，基线另有 9 个未改动文件超限，本分支新增超限为 0 |
| [CI](../../../.github/workflows/desktop-contracts.yml) 本地演练 | 六组共 16 个共同用例。相同清单通过，删掉一个 Agent 用例后 diff 拒绝并列出差异 | 从 YAML 提取实际收集与比对命令，在临时目录执行。使用本地 Cargo 清单和独立编译目录，指定运行器系统为 macOS。对照清单均来自同一台 Mac，不是 Windows 结果 |
| `openspec validate support-windows-macos --strict` | 通过 | 通过现有本机托管 OpenSpec 入口校验纯工程变更，未修改 Current Spec |

有一次默认并发 Core 全量运行中，`project::tests::manifest_writer_rejects_stale_and_corrupt_sources_without_overwriting_them` 未得到预期的 `ProjectControlConflict`。当时断言未打印实际返回值。项目相关 28 个场景串行通过，最新测试二进制单独连续执行该场景 50 次通过。随后默认并发完整复跑也通过。未改动断言或加入自动重试，尚未确认这次失败的原因。

## 本轮交付与独立 CR

| 位置 | 已实施 | 验证重点 |
|---|---|---|
| [目标清单](../../../tooling/build/src/desktop-target.ts) | 统一下载依赖、声明、工具路径、资源目录与更新键。Preview 缓存含目标，合并目录按产品、平台和架构替换 | 构建与发行四组测试覆盖不支持的组合、缺文件、目录重复、保留其他平台和重复发布。Windows 更新键仅用于目标映射，正式清单在安装器及目标核验接入前拒绝输出 |
| [文件适配器](../../../crates/filesystem/src/lib.rs) | Unix 保留设备号及 inode。Windows 以卷序列号和完整 128 位文件标识生成带版本的项目回执，拒绝重解析点。工作树回执另属 B02 | 长路径、中文、空格、换行、已有目标、目录链接及同名文件替换。身份检查无法消除所有路径并发替换窗口 |
| [进程监管](../../../crates/process-supervisor/src/lib.rs) | macOS 保留原有进程树观察。Windows 先挂起，再绑定独立 Job，核对初始线程后激活。正常关闭沿用原有授权 | 共享场景验证非消费式退出观察和启动失败。Windows 专属用例覆盖父进程先退、立即派生、超时、分组隔离、激活失败和清理重试 |
| [存储集成](../../../crates/sdable-core/tests/native_storage.rs) | 两端运行实际 Core 的写入、替换、项目创建、删除和重启回执 | Windows 目录预检失败时，测试验证修改前拒绝和无待处理删除回执。它只能证明安全拒绝。放行 P07 必须在 Windows 上实际走完成功路径 |

独立审查先审查 `8bcd774e5..694c94d77`，再复核修复。末次只读复核确认数据库句柄与进程回滚问题均已修正，未发现新增阻断项。具体改动如下。

1. 目录同步改在创建、发布和删除前检查。Windows 对目录使用带写权限的句柄并先尝试同步。已创建的 SQLite 数据库和采集文件也使用可同步的文件句柄。提交后同步失败仍报告结果不确定。
2. Windows 私有文件在创建时设置受保护的 ACL，权限给所有者与系统，缺少持久 ACL 能力则拒绝。真实机器上仍需验证账户和文件系统组合。
3. 写入保留原始句柄，发布前、发布后及清理前复核身份。故障注入移走临时文件并放入同名替代品，校验替代品未被发布或误删。
4. 暂不开放 Windows 安装器更新清单。文件后缀和签名注释不能证明安装器来自可信构建，也不能证明它的目标架构。
5. Windows 进程回滚不能确认退出时，向 ACP 返回子进程、Job 和原始错误。登记后重试清理。已确认清理的失败启动跳过业务退出码判断和 Provider 正常关闭通知，允许会话重试。

## 尚未验证

本机已安装 Rust 的 `x86_64-pc-windows-msvc` 标准库。在 macOS 上对 native-filesystem、process-supervisor、agent-transport、node-runtime-probe、preview-integration-protocol、writer-lock 和 process-control 运行 `cargo check --locked --offline --target x86_64-pc-windows-msvc --tests` 通过。完整 Core 的本地交叉编译在 ring 和 libsqlite3-sys 的 C 编译阶段缺少 MSVC 目标头文件 `assert.h` 和 `stdlib.h`。此处没有 Windows 执行结果。

未推送分支、触发远端工作流或修改必需检查。尚未验收 Windows Host、实际 Agent、管道背压、应用登记与业务执行顺序、崩溃恢复、真实文件权限和进程回收。未验证安装器签名、升级、隔离容器和原生自动化。完整平台支持按 M1–M4 分别验收。
