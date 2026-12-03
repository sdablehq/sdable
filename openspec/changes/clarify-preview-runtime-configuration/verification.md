# Verification

日期：2026-09-29。状态：Proposed，工程实现与外部验证；没有记录 Human Accept 或推广 Current。

## 已执行结果
- Core runtime 与相关 Change runtime：54 passed，1 个依赖外部 snapshot 的测试 ignored。
- Desktop 受影响 Suite：40 passed，4 个显式 live fixture 测试默认 ignored；涵盖 Bundle freeze/recovery/lock、Preview 共享入口、语义顺序、截图保留、Tilt owner、NativeSessions 假进程协议。
- 浏览器 Preview lifecycle：19 passed；新增 warning 场景另行生成并查看了动画结束后的截图，hover/focus 及停止后手动再启动通过。
- Catalog/Scenario：17 passed；Current coverage 矩阵成功生成，Proposed 13/13 场景均有映射，完整保留所修改 Requirement 的既有 Scenario。
- OpenSpec：本 Change 和 service-configuration、preview-runtime、managed-execution Current 严格校验通过。
- TypeScript noEmit、source-size、git diff --check 通过。
- 最终源码重新构建的实际 Tilt + Node + Preview worker stop/change-config/start：1 passed（18.95s）；新进程环境值更新，工作区保留，监督进程释放。
- Bundle 使用锁修复后，对原先复现假忙的并行 Suite 有界重复 10 次，全部通过；每次包含确定性的重复描述符寿命测试。

## 实际命令
所有 Cargo 产物写入独立测试目录；复用已有依赖编译缓存后重新编译本次源码。未覆盖正式发布产物。

~~~sh
export CARGO_TARGET_DIR="$PWD/.test-results/preview-configuration/cargo-target"
export CARGO_PROFILE_TEST_DEBUG=0
export CARGO_PROFILE_DEV_DEBUG=0
cargo test --offline --locked -p sdable-core --lib runtime::
cargo test --offline --locked --manifest-path src-tauri/Cargo.toml --lib --no-default-features -- service_bundle:: preview_bundle::service:: native_preview::sessions:: commands::preview_lifecycle:: commands::attempt_runtime_lifecycle::configuration_tests:: commands::execution_and_acceptance:: workspace_tilt::
cargo build --offline --locked --manifest-path src-tauri/Cargo.toml --no-default-features --bin sdable-desktop
SDABLE_TEST_NODE=/opt/homebrew/bin/node SDABLE_TEST_WORKSPACE_WORKER="$CARGO_TARGET_DIR/debug/sdable-desktop" cargo test --offline --locked --manifest-path src-tauri/Cargo.toml --lib --no-default-features workspace_tilt::tests::live_preview_stop_start_reuses_workspace_and_releases_supervisor -- --exact --ignored --nocapture
node node_modules/@playwright/test/cli.js test quality/cases/preview/preview-lifecycle.spec.ts --workers=1
node node_modules/typescript/bin/tsc -p tsconfig.app.json --noEmit --incremental false
SDABLE_BUNDLE_WRITER_LOCK="$CARGO_TARGET_DIR/debug/bundle-writer-lock" node --test quality/cases/catalog/scenarios.test.mjs quality/cases/catalog/repository.test.mjs
node quality/run-test-plan.mjs coverage
node quality/checks/check-source-size.mjs
node .runtime/openspec/package/bin/openspec.js validate clarify-preview-runtime-configuration --strict --no-interactive
~~~

## 失败诊断与恢复证据
- 新工作树第一次 Catalog 测试缺少默认 target/debug 的 writer helper；指定本次独立 target 中实际构建的 helper 后 17 项通过，没有放宽断言。
- 一次宽 live 选择误包含 tricycle fixture，在所需 fixture 环境变量缺失处失败；它没有执行容器用例。本次实际进程验收使用精确的 Web Preview stop/start 用例；其他 live 用例不计为通过。
- 并行 Suite 复现了 Bundle 卸载提前收到 operation-in-progress 的失败。增加实际错误输出后确认使用锁未显式释放；新增重复描述符测试并采用与 WriterLease 相同的显式 unlock-on-drop，仍验证独立活跃使用者、Native Session 和 unsettled 运行阻止卸载。没有把 busy 或其他错误泛化为成功。
- async_caller_runs_sync_bundle_validation_on_blocking_worker 中的嵌套 runtime panic 是既有 catch_unwind 断言的预期输入，测试最终通过。
- 编译仍有既有未使用方法/常量警告，本次没有新增编译警告。

## 证据限制
真实 Tilt smoke 使用临时 Workspace、实际 worker 和本地源码 Bundle fixture，证明实际进程重启、更换环境配置、工作区保留和监督释放；它不等于签名 Bundle 安装验证或 Tauri 原生窗口验收。
NativeSessions 测试是实际子进程的 fake driver/worker 协议测试，不是原生窗口或真实 Agent。
当前工具未提供 SDable 的真实 Agent 治理入口，本轮保留外部实现边界。未安装/替换用户正在运行的 App，未修改用户数据库；原生 App、真实 Agent 和 Human Accept 均未验证。
