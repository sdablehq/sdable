# 存储升级与恢复收口验证

日期：2026-09-30。状态：第九轮隔离原生与真实 Agent 完整验证通过，ACP 工具恢复 fix 已独立提交为 `4d7619de`；五份 Current、既有 Catalog、三个 Change 归档及已承接 delta 清理已在用户直接确认后执行。范围和问题归组见 [closeout.md](closeout.md)。本记录不代表 Human Definition 确认、Accept 或发布；其他目标以外的问题只记录、不施工。

## 源码与隔离边界

- 本任务基于 `74ccbf68578c8cdd9b36fd7ee0538c9eb6bc7eb7`，工作分支为 `codex/storage-recovery-closeout`。原生验收确认 Host 恢复命令误拒自身停写 guard；本轮在该入口修复，同时收束单个 writer 指纹、现有原生脚本与 Spec/coverage。Core 转换执行器、数据版本及已冻结来源保持不变。
- 对比已验证的 `08cd7b83f9fe6c5203e71b73138eed3e5b2ac5a1`，Core `storage_compatibility`、`project_storage` 与 Host `storage_upgrade`、`application_storage` 目录无源码差异；`storage_maintenance/projects.rs` 的恢复入口另作本轮验证。旧回归只复用其实际证明范围；下表另外记录本工作树的实际执行。
- 原主工作树及其他上下文的改动保持独立。本轮所有可写数据来自随机测试目录；没有操作正式用户 App Data、升级正式 Project 或安装正式 App。
- 本工作树拥有独立 Cargo target；原生验收另建私有 source、target 和 App identifier，不复制其他 checkout 的编译产物。

## 本工作树已执行的机械验证

日志位于本工作树 `.test-results/storage-closeout/`。下列均为实际执行结果，未将测试发现或 Catalog 绑定当作通过。

| 命令或范围 | 实际结果 | 证据 |
| --- | --- | --- |
| `cargo test --locked -p sdable-desktop --lib --no-default-features service_bundle:: -- --test-threads=1` | 6 passed，0 failed，0 ignored；配置冻结、失败重启、恢复记录和卸载排他 | `service-bundle.log` |
| `cargo test --locked -p sdable-core storage_compatibility:: -- --test-threads=1` | 73 passed，0 failed，0 ignored；77.17 秒。其余 bin harness 为 0 匹配，不计作额外通过 | `core-storage.log` |
| `cargo test --locked -p sdable-desktop --lib --no-default-features storage_upgrade:: -- --test-threads=1` | 13 passed，0 failed，0 ignored；逐段提交、rollback、提交后响应/上报丢失、缺步及未知/未来格式 | `host-upgrade.log` |
| `cargo test --locked -p sdable-desktop --lib --no-default-features storage_maintenance::projects::tests -- --test-threads=1` | 2 passed；真实 stop guard 自身准入、竞争启动/移除拒绝、失败释放与重试 | 本轮实际命令输出 |
| `cargo test --locked -p sdable-desktop --lib --no-default-features storage_maintenance:: -- --test-threads=1` | 16 passed，0 failed，0 ignored；1.36 秒。包含上述 2 项，另覆盖所属维护入口、来源拒绝及重开 | `host-maintenance.log` |
| `cargo test --locked -p sdable-desktop --lib --no-default-features commands::project_semantics_registry::execution_stop_tests -- --test-threads=1` | 9 passed；共享停止边界的既有调用方回归 | 本轮实际命令输出 |
| `SDABLE_TEST_BUNDLE_WRITER_LOCK=target/debug/bundle-writer-lock node --test`，选择下列六个现有文件 | 24 passed，0 failed，0 skipped | `bundle-and-provenance.log` |
| `node scripts/check-storage-writers.mjs` | 91 个 source boundary 通过；仅刷新已经复核的 `service_bundle.rs` 写入表达式指纹 | 实际命令输出 |
| `node --test quality/cases/scripts/{storage-distribution,storage-writers,release-framework}.test.mjs` | 24 passed，0 failed，0 skipped；1.14 秒 | 本轮实际命令输出 |
| `node scripts/check-release-framework.mjs check`；`node quality/checks/check-quality-boundary.mjs`；`node quality/checks/check-source-size.mjs` | 3 个发布物归属一致；源码隔离通过；既有 1000 行及中央声明目录规则通过 | 本轮实际命令输出 |

六个 Node 文件为 `quality/cases/runtime/service-bundle/{storage-formats,storage-maintenance,state,managed-json}.test.mjs` 和 `quality/cases/scripts/{storage-compatibility,session-history-provenance}.test.mjs`。它们覆盖三种明确登记的无版本 Bundle 来源、退役 foreground 协议、备份/receipt/retry、活进程与未知格式拒绝，以及两份真实旧 Core 执行器生成的十二个 Session 来源产物。

Project removal 来源另外核对到历史 `2d20cc088` writer 的 DDL、partial index、phase 编码、receipt 字段和 `begin()` 可达形态。当前 fixture 为依该真实定义构造的测试输入，不能称为历史二进制直接导出的数据库；本轮没有因此新建来源生成框架或扩大支持范围。

## 实际 CLI 拒写与进程中断恢复

旧 CLI 从干净的 `08d2a5d747b692a2c0dd3a63aa3d4e7dd8e49df7` worktree 执行 `cargo build --offline --locked -p sdable-core --bin upgrade-storage`，所有产物写入本任务目录，未更改旧源。旧 CLI 的 manifest 声明 layout 2 / Runtime 9 / Session 17。本轮当前 CLI 由本工作树同名 Cargo bin 构建。

| 产物 | SHA-256 |
| --- | --- |
| 旧 `upgrade-storage` | `0d6e1d6537675258635dc6f1ffcfa31f725302c4972e933f7abbe69fabd309cf` |
| 当前 `upgrade-storage` | `0af1671afa7ba3f779f022d32f6ab2731ecc41afb9927d2f21c4dd5fb0b2f094` |

隔离来源使用已核对 provenance 的 `quality/fixtures/storage-history/08d2a5d74/v16.sql`，保留固定历史 Project/Session 身份，并附带约 17 MiB 的独立材料样本。它是脱敏来源演练，不是用户生产数据或任意手改内部数据后的兼容声明。实际记录为 `.test-results/storage-closeout/storage-cli-recovery-c88dw1pm/result.json` 及同目录 stdout/stderr：

1. 另一进程持有 `.project-data-owner.lock` 时，当前 `project prepare ... --confirm-offline` 拒绝并保留所有 source 文件哈希；错误 code 为 `20513`，cause 为 `Busy`。
2. 管理目录设置为仅可读/进入时，同一命令在真实 OS `PermissionDenied` 下拒绝，原 source 文件哈希不变；恢复原目录权限后可继续。
3. 备份提交后收到 `convert` phase，向本次启动的 CLI 子进程发送 `SIGKILL`；退出码 `-9`，原 source 文件哈希不变。`project pending` 找到原请求 `upgrade-cdfbb83fcf9f23c40af257d0404d854ed6a2e5d8f65e70c9e56ff1107451be47`。
4. 再运行当前 CLI，原请求变为 `completed`，目标 layout 3 / Runtime 10，历史 Turn 指纹保持；再次运行没有 backup/convert phase。该次恢复耗时约 1.72 秒。
5. 实际旧 CLI 对这一升级产物运行只读 `project preflight`，报告 `class=future`、source 3 / target 2；输入集合哈希保持不变。该证据限定于上述旧 CLI，不冒称全部历史 App 或 Bundle 二进制的并存测试。
6. 为区分只读识别与实际拒写，另复制该目标集合，再用同一旧 CLI 实际执行 `project prepare ... --confirm-offline`。命令退出码 1，仅到 `inspect`，明确拒绝 `Future`；12 个持久文件的前后哈希相同。记录为 `.test-results/storage-closeout/old-cli-write-refusal-sqf_x59x/result.json`。哈希清单排除 SQLite SHM 和零长度 WAL，没有排除已提交 WAL；该副本没有进入转换或发布。

这是进程中断、实际权限失败和跨进程排他的证据，不是物理断电或真实磁盘耗尽实验。逐段 rollback、集合移动后恢复、WAL 已提交内容和响应丢失仍由上列 owner 测试及已有回归证明。空间/耗时仅报告受控样本，不构成任意规模承诺。

另在原始备份的独立副本运行一次正常升级，并以 5 ms 目标间隔采集 678 个文件大小样本：source 为 17,957,003 bytes，完成耗时 4.54 秒，观察到的逻辑文件总量峰值为 53,905,554 bytes，文件 allocated-block 总和峰值为 53,919,744 bytes。当前预检针对该输入的估算需用空间为 138,936,876 bytes。记录为 `.test-results/storage-closeout/storage-copy-measurement-aajnt83d/result.json` 和 `samples.json`。采样可能漏过更短暂的峰值，APFS 共享块也可能被逐文件重复计数；这个数据只说明该脱敏样本，不是空间预留、任意规模上限或一般延迟保证。

## 原生与真实 Agent

第一轮私有原生构建已完成，但验收在 `installLegacyProjectFixture` 的旧 `user_version=2` 断言处失败，尚未进入旧项目升级或 Agent。失败结果保留于 `sdable-storage-native-f9XEnG`，产物 SHA-256 为 `3df654e10ae1873929b118628ff75ddb47700fd71d5a700420ea81aa2b45808d`。该失败不计作原生通过；现有 fixture 正按已归集的最新 layout/Runtime 合约修正。

第二轮在 layout 1→2→3 与原生 Board 回读后，因脚本仍试图从已离开的 Projects 列表点击第二个 Project 而失败，证据 `sdable-storage-native-CYWNcR`。改为通过同一原生 Wry 的正式 `prepare_project` 命令准备第二个 Project；没有改产品入口。

第三轮 `sdable-storage-native-7ndu55` 完成七源 App 准备、layout 1→2→3、旧执行器 layout 2→3、Session/账本/receipt 回读和两个 Project 二次启动，但在 `explicit-historical-backup-restore` 返回 `90511`。调用链确认是 Host 恢复入口把自己刚取得的 `stopping_projects` 标记当外部停止冲突，并非来源格式错误。此轮保留为失败，不计整体原生通过；修复必须保留原 stop guard，而不能调整测试绕过恢复。逐阶段快照与 `failure.json` 留在该目录。

第四轮 `sdable-storage-native-NJ9mbF` 在全新依赖编译期间退出，109.20 秒，未启动 App。失败时磁盘仅余约 119 MiB，随后本任务写清理回执实际收到 `OSError: [Errno 28] No space left on device`。Tauri 末端错误未被脚本的 4000 字符截断记录保留，因此构建因容量失败是环境证据支持的归因，不冒称捕获了该子进程的完整 ENOSPC 输出。先核对前三轮目录没有活动进程，再仅删除这三个本任务目录的 `cargo-target/debug/deps` 与 `incremental`；保留 App、原执行文件、SQLite build 库/指纹、source、测试数据和失败日志，六个 App/执行文件前后 SHA-256 相同。清理后可用空间 11.53 GiB，记录为 `.test-results/storage-closeout/native-cache-cleanup.json`。后续仍使用全新 source/target，不复用失败产物。

第五轮 `sdable-storage-native-piYe8Q` 用相同源码重新构建，187.79 秒，完成升级和再次启动并越过 Host 自拒绝，但脚本未处理 `Restore source changed after planning`。失败后的隔离数据库存在 `storage-maintenance:<project>:changes` 的空 Stop 回执，历史 Session/Turn/原 receipt 保持相同。沿调用链及现有中英文 `storageRestoreWarning` 确认：停写改变来源时拒绝旧计划、要求重新检查并明确确认，是既有安全语义；本轮不改生产停写或弱化 Core source checksum。脚本将从当前启动取得计划，明确验证第一次拒绝，然后另行确认同一备份的新计划完成恢复。该轮仍保留为失败，不把 Root 找到的预期拒绝改记成整体验收通过。

第六轮 `sdable-storage-native-RqsE4N` 已完成第一次来源变化拒绝、blocked 状态、历史/备份不变、无 pending restore，以及重新检查后明确确认新计划；这些结果记录在 `historical-restore-reconfirmation.json`。失败发生于第二次显式恢复，返回 `90511` 和精确的受管进程或 Agent 连接仍忙诊断。该门禁位于恢复写入前；日志没有 owner 快照，无法确认具体占用者，不称为已修复的生产缺陷。脚本仅对这一个准入拒绝做 30 秒内的同计划重试，每次重新核对完整计划及历史/备份无变化，不自动换计划或降低门禁。此轮仍计失败，真实 Agent 阶段尚未开始。

后续只读核对发现第一、二、四、五轮的整个 `cargo-target` 已不在原临时路径，本任务前述缓存清理回执只能证明清理当时产物哈希未变，不能证明它们至今仍存在。其余 source、数据、身份记录和失败日志保留。删除来源未查明，按旁路问题只记录；第六轮 App 当时仍在，实读 SHA-256 与身份记录均为 `0dbb508c1ed164e78e611470be2c5fef3c0b95f8b46846319bcb090b60622e72`。最终成功产物将另复制保存并核验身份。

历史 helper 的三类配置 owner 修正后，其单测 1/1 通过；对一次性原生 Project 副本执行实际当前 CLI `project preflight`，退出码 0，明确为 `supported-old`、layout 2→3。一次性外围脚本最初误把该枚举断言为 camelCase 而退出 1，此失败不冒称整段通过。旧 producer SQL 没有真实 Provider binding，历史数据保存与真实 Provider 会话续接分别证明。

第七轮 `sdable-storage-native-6PAkZf` 已完成 App 与两个 Project 的升级、历史回读、重复启动、来源变化拒绝与明确重新确认后的备份恢复，以及首轮真实 Codex ToolGateway 创建 Draft。随后重启成功读取原 Session 的历史状态，但第二轮 `send_agent_message` 返回 `30003` / `codex model catalog is not ready`。首次启动的模型目录准备没有被脚本复用于重启后的发送入口；这轮仍为失败，不将先前部分通过改记成整体通过。隔离数据库只读核对到首轮 completed Turn 一条、原 fixture 与首轮 Draft 两个 Change，另保留第二次发送的 failed ActionExecution receipt；拒绝发生在注册第二个 Turn 之前，不能表述为完全没有持久副作用。App SHA-256 为 `7626bd5b3c4d05f180adbd01115e48ad6c2a206cbc702592c861aa6627c79dfb`，与该轮身份文件、现场实读及保全副本相同，副本位于 `.test-results/storage-closeout/artifacts/attempt-7/`。

第八轮 `sdable-storage-native-spOtjT` 实际执行 381.78 秒，整体结果为 0 passed / 1 failed。升级、历史回读、重复启动、来源变化拒绝、明确重新确认后的备份恢复，以及首轮真实 Agent Draft 创建均已越过断言；重启后的模型目录也已 ready。第二个 Turn 返回 completed，Core/Provider 绑定与两个 Turn 身份、状态检查通过，但业务查询没有找到指定第二个 Draft，在 `real-agent-continuation` 失败。完成态或同一绑定不能代替业务结果，这轮仍计失败，未启动第九轮。

只读定位到该唯一 bound Provider Session 的记录：首轮调用 `sdable_create_change` 成功；第二轮尝试同一工具时返回 `TypeError: tools.mcp__sdable__sdable_create_change is not a function`，精确查询工具目录为空，最终回复说明本 Turn 工具不可用。隔离 Core 数据库只有原 fixture 和首轮 Draft、两条 completed Turn；没有第二个 Draft 或对应工具效果。该事实把失败定位到恢复后的 Provider 工具暴露链，排除标题查询断言错误。静态链指向 resume 期间 history-read 抑制工具目录、新 sidecar 缓存空表且恢复后未触发 toolsChanged 的候选时序；仍需生产边界测试确认机制。按用户旁路约束先只记录，已请求是否将该 Agent 恢复问题纳入本次，未擅自修改产品或降低验收条件。

第八轮 App、源码身份、storage/restore 证据、失败和完整外层日志已保全到 `.test-results/storage-closeout/artifacts/attempt-8/`。可执行文件 SHA-256 为 `f1f0b1b14da3fac8ff25a213312b28675711a190b62a9d402a09f322a252a03b`。其源码身份包含 12 个实际输入哈希，基础 Git HEAD 仍为本任务开始的 `74ccbf6`，不得把带本任务未提交源码的构建误称为该基础提交的原样产物。

## 第九轮最终原生与 Agent 结果

用户明确授权按 ACP 成熟协议修复工具发现后，Host bridge 的邻近单测和生产 stdio MCP 回归均先复现空目录，再在修复后通过。根因、完整关联路径、Spec 与独立 fix 记录见 [MCP 恢复修复](../delegate-conversation-history-to-agents/mcp-recovery-fix.md)。此前八轮失败按原状态保留，未被改记为通过。

第九轮使用全新临时 source/target 和随机 App identity。`storage_compatibility_native_full -- --ignored --exact --nocapture` 实际 1 passed、0 failed、0 ignored，364.36 秒；2026-09-30T14:01:37.911Z 完成业务结果记录。以下断言均在同一构建上实际通过：

1. 七来源 App 准备、layout 1→2→3 Project 及旧 producer layout 2→3 Project，保留原业务事件、receipt 和历史事实。
2. 二次启动、来源变化拒绝、重新检查并明确确认同一备份的新恢复计划、显式恢复和恢复后重新准备。
3. 首轮真实 Codex ToolGateway 创建 Draft；App 重启后原 Core/Provider Session 与工作区保持，实际历史状态为 `loaded`，分页查到首条输入。
4. 同一绑定的第二 Turn 再次通过 SDable 工具创建不同 Draft；两个 Turn 的身份与 completed 状态、两个 Draft 的 Draft 状态和原有存储事实均由业务 API 独立读回。

证据与 App 位于 `.test-results/storage-closeout/artifacts/attempt-9/`：`result.json`、`agent-history-continuation.json`、`storage-evidence.json`、三份 historical-restore 记录、源码身份和原始日志。18 个相关输入指纹分别核对原 worktree、构建副本与最终保全产物。可执行文件 SHA-256：`785ae56cf37ae150f7ff2f67bcf0df0a1841556016fc47c9c878f078efffe8ce`。构建基于 `74ccbf6` 及当时记录的本任务修改；后续只做文档/Catalog 收口时仍须核对这些输入，不把 commit 本身当运行证据。

## 本轮隔离构建的分发与 SQLite 边界

第八轮实际可执行文件的 `verifyApplicationStorage` 通过 16 个应用/Core 格式，`check-storage-compatibility.mjs --executable` 通过包含 Runtime 的 19 个格式。`check-tauri-bundle.mjs` 通过资源存在及排除项后，在正式产物隔离处拒绝该验收构建中的 `SDABLE_NATIVE_ACCEPTANCE_NODE`、`Host-owned Cua native acceptance started` 和 `quality-automation-permissions`。没有改检查或删除标记绕过门禁；这是带测试入口的隔离验收 App，不能称为正式分发包或安装到用户环境。本轮未取得新的正式发布包门禁通过记录。

本轮 fresh target 的 `libsqlite3-sys 0.38.2` 指纹包含 `bundled` 与 `cc`，编译输出明确 `static=sqlite3` 且链接搜索路径属于本轮 target。`otool -L` 未发现 SQLite 动态库依赖。实际来源为 vendored SQLite `3.53.2`，source ID 为 `2026-06-03 19:12:13 d6e03d8c777cfa2d35e3b60d8ec3e0187f3e9f99d8e2ee9cac695fd6fcdf1a24`；这只证明来源绑定，不代表额外认证。

第九轮重新对实际保全 App 执行同样核对：应用/Core 16 格式和含 Runtime 的 19 格式通过；正式分发门禁仍按同三项测试标记拒绝，未弱化检查。`artifact-validation.json` 记录原生全链通过与正式分发未批准的不同结果。`sqlite-provenance.json` 重新绑定第九轮 fresh target 的 bundled/cc 指纹、静态库、来源摘要和实际可执行文件，来源版本与下表摘要一致。

| 对象 | SHA-256 |
| --- | --- |
| `Cargo.lock` | `c4e6398ef4add40c677aad59629b8486887c0e89cdb30bb1b247d362819d5ffc` |
| crate registry checksum | `f1d20bef17f513b9b3004532233187769cd072d790971f4e4da0e346eb6401e8` |
| `sqlite3.c` | `0a409f1633283fa31a9126b11fbfd64a1991c5d30defad07e5745d4667f5e23d` |
| `sqlite3.h` | `9e69a1353a4288450b0d5239ede11fc7f1f4c8e5eb07491fc8317eacb5b7de7e` |
| 本轮 `libsqlite3.a` | `07455fd9dcf8930388eb944c6c8bbbb583c39a41e9b88abe8a51b9fc427e92f4` |

## Spec 与 coverage 复核

推广前 `openspec validate --all --strict` 为 68 项通过。推广并归档三个 Change 后重新执行为 65 项通过、0 失败，日志为 `promotion-openspec.log`。既有 Scenario 解析器、Catalog schema 与消费者投影确认：五份 Current 共 161 个 Scenario，原有 108 个地址全部保留，缺失可执行绑定与 basis 漂移均为 0；50 个 Definition 身份及全部旧绑定保持。结构覆盖不能代替实际执行。

Catalog/Scenario 消费者及新接入的历史来源 helper 回归实际 18/18 通过、0 skipped，日志为 `promotion-catalog-tests.log`。Writer 91 边界、source-size、quality boundary 与三个发布单元归属检查通过。剩余 storage delta 的四个 Requirement 与 Current 正文和全部继承 Scenario 一致，仅附加原定四个更广验收场景；归档的原 Spec/设计/验证文件保留，直接受影响链接已校验。

推广后全仓 Current 共 1546 个 Scenario（推广前 1493），其中仍有 3 个既存不可执行绑定，均属 `workspace-runtime` 的“Service 准备与启动使用明确执行环境”：`Tauri 静态资源完成后再编译`、`新环境不复用过期准备结论`、`自定义镜像内执行 Setup 和 Start`。它们在本轮未改的 Current 中已存在，与本次存储范围无关，按用户要求只记录、不处理；没有把全仓 coverage 宣称为全绿。

## 声明边界

- 已完成 **Project** 升级备份可在原 plan/receipt/snapshot 验证后恢复为当前目标，不依赖旧执行器源码字节。Host App 准备代次回滚仍要求原执行器、无后续业务写入，并保持业务启动关闭；本轮不修改该实现。
- 保留受管路径、准备/导入元数据及未知 trigger 拒绝；撤回先前未实施的宽松校验、自动退役暂存与跨执行器 Sealed 恢复提案，不将撤回记为实现通过。
- 手动安装的 macOS 构建是本轮原生范围。签名内部更新、自动更新渠道、物理断电认证和任意历史二进制共存不从本记录推断；它们原有 Proposed 交付条件不得被批量勾选。
- 本轮限定的原生与真实 Codex 验证已通过；更广发布/Human 门禁仍未完成。代码与证据已由 `4d7619de`、`9de90353` 工程提交，后续 Current 推广仅承接本次已经成立的限定范围。
- 推广、保留 Proposed、coverage 与归档的具体范围见 [Current 推广方案](current-promotion-review.md)。自动批准审查此前因具体范围授权不足而拒绝执行；没有分拆或间接绕过。用户对重新列明的范围直接确认后，本次操作获准；执行前重新核验第九轮原生成功结果、18 份输入源码与保全 App 哈希，旧 108 个 Scenario 和现有 50 个 Definition 均保留。历史快照及执行回执位于 `.test-results/storage-closeout/pre-promotion/`、`current-promotion.json`。

## 2026-10-01 与 init 的集成验证及已知例外

集成父提交为本任务的 `ac281f02fad4ea570836d637f80fc022efbe3e00` 与 `init` 的 `bac937c1e23e026cbd1221113ba3bae9e40611df`。本任务范围包含 ACP MCP 恢复修复 `4d7619def`、恢复所有权与原生验收 `9de903535`、已验证存储 Current 收口 `ac281f02f`。

两处文本冲突位于会话 Change 的 tasks 与共享 Catalog：保留 init 的展示 Current 收口及本任务的 ACP 恢复任务，章节重新编号；Catalog 保留双方 Definition、执行配置和精确 Scenario 绑定。coverage 说明同步为当前 141 条 Proposed 地址与 12 条已推广存储 Scenario 的历史映射。除本段记录增补外，3130 个单侧修改或相同结果路径与相应父提交逐字一致；本任务 14 个实现、测试、登记及原生 runner 文件与合并前 HEAD 相同。

日志和机器核对结果位于本工作树 `.test-results/storage-closeout/integration-*`；它们不是正式 Run Store 发布。

| 已执行检查 | 实际结果 |
| --- | --- |
| Core：`cargo test --locked -p sdable-core --lib -- --test-threads=1 storage_compatibility:: error::` | 90 passed，0 failed，0 ignored；63.68 秒。日志 `integration-core.log`。 |
| Host：`cargo test --manifest-path src-tauri/Cargo.toml --lib --no-default-features --locked -- --test-threads=1 agent_runtime:: storage_maintenance:: storage_upgrade:: commands::project_semantics_registry::execution_stop_tests startup_preparation:: response::` | 208 passed，2 failed，29 ignored；34.10 秒。两项失败如下，未改写为通过；日志 `integration-host.log`。 |
| Node：Catalog、历史 producer、MCP schema/annotations/bridge、错误投影与 Session feedback 共 8 个相关测试文件 | 52 passed，0 failed，0 skipped；日志 `integration-node.log`。 |
| TypeScript：`tsc --project tsconfig.app.json --noEmit --incremental false` | 退出码 0；日志 `integration-typescript.log`。 |
| OpenSpec 全部 strict 校验 | 70 passed，0 failed；日志 `integration-openspec.log`。 |
| Catalog 与 Scenario | 50 个 Definition；双方 3996 / 3879 条绑定均保留；1548 条 Current Scenario 中本次相关 262 条无覆盖问题。其余 3 条既有 workspace-runtime 未执行映射保持原状。 |
| writer、源码隔离、文件尺寸、发布框架与链接 | 91 个写入边界、既有源码门禁、3 个发布物归属检查通过；50 份相关 Markdown 的内部文件链接无缺失。 |

2026-10-01，用户在知悉以下两项错误模型断言失配后，明确授权将二者作为本次合并的已知例外并继续合并。该决定仅用于本次工程整合：不删除或跳过测试，不修改断言，不将失败记录成通过，不扩大存储支持范围，也不代表发布或 Human Accept。

1. `agent_runtime::context_mcp_tests::module_errors_round_trip_through_the_real_agent_mcp_transport`：用例调用真实错误生产者两次，再要求含 errorId 的完整对象相等；init 的 `ff04be249` 为独立失败分别分配 ID。原始失败日志只有 errorId 不同。对同一实例做完整透传比较的修正已在另一错误模型上下文验证，但其未提交改动不包含在本次合并树中。
2. `storage_maintenance::tests::malformed_application_json_keeps_parse_cause_through_maintenance_refusal`：用例要求 sources 至少两个节点；init 的错误投影跳过透明载体，这一损坏 JSON 场景仅有真实解析原因。后续统一原因接口同样不把输入载体作为因果节点，该上下文现有测试程序的单独复跑仍在此数量断言失败。本任务保留原断言及失败，后续应按真实解析原因和源文件不变的语义统一收口。

第九轮隔离原生与真实 Codex 结果仍只证明其当时绑定的构建。此次集成改变其 18 个绑定输入中的 Cargo.lock，未重跑合并后完整原生打包验收；不得将此前成功产物称为本次合并产物的原生验收。其余 ignored、物理断电、真实生产规模及发布限制继续沿用上文。
