# 验证记录

## 有边界的问题归集

| 现象与触发条件 | 证据及原因 | 责任边界与处理 |
| --- | --- | --- |
| 首次 Preview/Change Service 启动，没有旧 owner | attempt_runtime_lifecycle 构造空 RunSpec.directory；workspace_tilt 在分配 generation 前调用 claim；新 owner 的 Tiltfile 为相对路径，验证先于持久发布失败 | Tilt 编排先确定 generation，再 claim；成功取得 owner 后才发布材料与启动进程 |
| 已有 owner 或旧测试未暴露首次启动失败 | 已有文件走 open 分支；旧 fixture 预填绝对 directory，掩盖生产输入 | fixture 与生产输入对齐；邻近回归从空目录执行完整启动、失败清理与再次启动 |
| 真实 Tilt smoke 已越过 receipt 校验，但 Bundle 启停报缺少 ajv | 原 smoke 只复制 runtime/service-bundle 顶层源文件，遗漏打包后的 Ajv、writer-lock helper 和运行存储声明 | 测试装配复用 stageServiceBundle、buildWriterLock 与 prepareRuntimeStorage；没有改动产品 Bundle 执行规则 |

最小修复归属 workspace_tilt 的启动编排；复用既有 claim/recover、writer lease、不可变 freeze、PID gate 和停止确认。
没有修改 owner 校验、持久格式、历史迁移源码、用户数据、Core 生命周期或 Provider 责任。
创建候选 owner 的 Validation 发生在 owner.json 发布之前，因此本次修复不需要删除旧回执。

## 修复前复现

在仅加入回归与空目录 fixture、尚未调整生产启动顺序时执行：

    CARGO_TARGET_DIR=.test-results/tilt-owner-initialization/cargo-target CARGO_PROFILE_TEST_DEBUG=0 cargo test --offline --locked --manifest-path src-tauri/Cargo.toml --lib --no-default-features workspace_tilt::startup_tests::first_start_and_failed_process_retry_allocate_valid_owner_generations -- --exact --nocapture

测试实际执行并失败（0 passed, 1 failed），内部错误为：

    Source(SharedSource(Validation("Invalid Tilt ownership receipt")))

该证据确认生产输入形状可在 owner 创建边界重现报告的校验错误；没有依赖手动制造损坏回执。

## 修复后验证

- 同一隔离 Cargo 目录运行 workspace_tilt::：16 passed、0 failed、4 ignored。覆盖新建 owner 的绝对目录、冻结材料与回执一致性、失败进程清理、停止后重试采用新 generation、旧材料保留，以及非法/未来/原始旧格式回执、live owner 拒绝接管、Prepared 恢复、Provider 清理失败保留回执、pending upgrade 与启动 gate。
- 其中未知旧 owner 回归额外验证：拒绝后不发布新 generation 目录。
- 使用同一隔离 Cargo 目录、CARGO_PROFILE_DEV_DEBUG=0 构建当前源码的 sdable-desktop worker，构建通过。
- 实际执行 ignored test：workspace_tilt::tests::live_preview_stop_start_reuses_workspace_and_releases_supervisor。最终 1 passed、0 failed，运行 41.66 秒。真实 Tilt、当前 workspace worker、本地 Node Service 与通过正式装配函数准备的本地 Bundle 完成启动就绪、停止释放监督进程、保留工作区材料、再次启动并 HTTP 回读。
- live smoke 首次执行因旧夹具缺少 ajv 失败；补齐生产装配后复验通过。失败运行遗留的孤儿 Tilt 已按精确 PID、进程组及该临时 generation 的命令身份核对后停止。
- 其余 3 个 ignored live test 未执行；不把映射或编译发现当成通过。
- node --test quality/cases/contracts/test-catalog.test.ts：7/7 通过，Current Scenario 内容与 Catalog 一致。
- Proposed coverage 检查：5 个 Scenario 均有映射，3 个继承 Scenario 逐字保留。
- OpenSpec strict：fix-tilt-owner-initialization、workspace-runtime、managed-json-persistence 均通过。
- source-size、限定 3 个本次 Rust 文件的 rustfmt --check、git diff --check 通过。Rust 构建存在仓库既有 dead_code 警告，未放宽检查或改动无关代码。

Rust 回归命令：

    CARGO_TARGET_DIR=.test-results/tilt-owner-initialization/cargo-target CARGO_PROFILE_TEST_DEBUG=0 cargo test --offline --locked --manifest-path src-tauri/Cargo.toml --lib --no-default-features workspace_tilt:: -- --nocapture

真实进程 smoke 命令（变量分别为所选 Node 的绝对路径与本次隔离构建 worker 的绝对路径）：

    SDABLE_TEST_NODE="<selected-node>" SDABLE_TEST_WORKSPACE_WORKER="<isolated-worker>" CARGO_NET_OFFLINE=true CARGO_TARGET_DIR=.test-results/tilt-owner-initialization/cargo-target CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 cargo test --offline --locked --manifest-path src-tauri/Cargo.toml --lib --no-default-features workspace_tilt::tests::live_preview_stop_start_reuses_workspace_and_releases_supervisor -- --ignored --exact --nocapture

## 证据范围与后续边界

编译与测试产物全部位于 .test-results/tilt-owner-initialization/cargo-target；live 数据位于 tempfile。未覆盖或安装正式 App 产物。
真实进程 smoke 使用本地装配 Bundle、测试 manifest 和测试服务，不等于正式签名 Bundle、已安装 SDable 原生界面或真实 Agent Turn 验收。当前工具上下文未提供 SDable Agent 入口；原生 App 与真实 Agent 复验仍待完成。
本次工程 commit 不代表 Current 推广、Definition 确认、Human Accept、合并或发布。

现有 workspace_tilt 已包含启动、停止、观测及恢复，但 RunSpec 同时作为调用输入和冻结材料；将不带 directory 的启动请求与内部完整运行记录分开，有助于避免夹具提前补全模块应负责的状态。该结构改进已形成独立的 [Attempt Tilt 编排边界设计](../encapsulate-tilt-supervision/design.md)，接口与迁移仍为 Proposed，尚未实施；也没有引入新的 pause 状态或暂停行为。
