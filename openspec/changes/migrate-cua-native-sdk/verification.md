# 验证记录

日期：2026-10-01。范围：官方 CUA 原生 SDK 替换、受影响调用方、分发和契约测试。本记录不宣称 SDable Run、Ready、Human Accept 或公开发布。

## 已执行检查

- `node .runtime/openspec/package/bin/openspec.js validate migrate-cua-native-sdk --strict`：通过。
- `node quality/run-test-plan.ts coverage`：通过，Current Scenario 映射正常；新增 delta 的逐场景映射见 [coverage.md](coverage.md)。检查修改 Requirement 后，Current 的 9 个 Scenario 全部保留，无缺失。
- `node quality/checks/check-source-size.ts` 与 `git diff --check`：通过；新增行为模块均远低于职责拆分门槛。
- `pnpm install --frozen-lockfile --offline --ignore-scripts`：通过，锁定 SDK 为 `@trycua/cua-driver@0.28.2`。
- `node --test runtime/preview-tauri/*.test.ts scripts/stage-cua-sdk.test.ts quality/cases/scripts/stage-cua-driver.test.ts quality/cases/scripts/release-packaging.test.ts quality/cases/runtime/preview-tauri/preview-agent-indicator.test.ts`：15/15 通过。
- `node --test quality/cases/contracts/native-capabilities.test.ts quality/cases/contracts/preview-window-identity.test.ts quality/cases/contracts/native-channel-lifecycle.test.ts quality/fixtures/fake-cua-sdk.test.ts`：21/21 通过。
- `node --test quality/cases/contracts/tauri-preview-window-management.test.ts quality/cases/contracts/preview-startup.test.ts`：22/22 通过。覆盖超时/终止清理、新运行恢复、PID 代次切换、窗口归属、Human presentation 恢复、Capture 及旧运行记录拒绝。
- `cargo test --manifest-path src-tauri/Cargo.toml native_preview:: --no-default-features`：17 通过，3 个已有的独立 native/Agent 验收项 ignored；没有把 ignored 计为通过。
- `pnpm exec tsc -p tsconfig.node.json --noEmit --incremental false --pretty false` 和 `pnpm exec tsc --project tsconfig.tests.json --noEmit`：通过。
- 在完整待提交源码快照中执行原样 `node quality/typecheck.ts`：通过，4 个 project、682 个维护中的源文件。快照来自 `git ls-files -co --exclude-standard -z` 中所有仍存在的文件，只连接现有 node_modules，不修改检查器或 tsconfig；逐文件摘要确认检查期间源码没有变化。
- `node scripts/stage-preview-tauri.ts`：通过，完整 staging 包含官方 SDK、native package、依赖闭包及既有原生辅助程序。产物按 ESM 入口实际加载成功，SDK 为 0.28.2，旧 `cua-transport.mjs` 不存在，`.dylib` 与 `.node` 均通过 `codesign --verify --strict`。
- 独立临时目录 staging 测试验证无指向 checkout 的 symlink、只交付 darwin-arm64 运行闭包、原生 FFI 加载及缺失 endpoint 的官方 Transport 错误。SDK staging helper 的变化只令 Tauri 包缓存失效。
- 生产目录旧 MCP framing、`tools/call`、`jsonrpc`、旧 transport import 和旧 fake MCP 入口检索为零；唯一保留的旧 transport 文件名用于删除过期 staging 文件。

## 首轮失败与收束

SDK 增加 PID 校验后，首轮联合测试中的模拟 SDK 尚未返回 PID，导致该夹具被正确拒绝。已修正夹具生产者以返回稳定的测试进程 PID，没有放宽生产身份校验。新夹具的静态 MJS 导入最初触发 TS7016，后续以局部显式消费接口、动态导入及 structured result 存在断言收束；完整源码快照的原样类型检查已通过。

## 保留的既有问题

1. 原工作目录 `node quality/typecheck.ts` 仍失败：0 个 project 编译失败、2508 个 uncovered source、562 个 untyped source；这两类路径全部位于 `.sdable/` 历史工作树。`quality/typecheck.ts` 的源码枚举未排除此目录，而这些工作树不是本次提交源文件。未修改扫描规则、删除历史工作树或忽略维护源码；完整待提交源码使用同一检查器的结果另列为通过。
2. `node scripts/stage-third-party-notices.ts --strict` 仍以 2 退出：收集 992 个包，runtimeGaps 为零，唯一 missingTexts 是既有 `is-mobile@5.0.0` 缺少许可正文。HEAD 的锁文件已包含该版本。新增 CUA SDK 与 Ubjs 依赖的许可正文、摘要和来源全部成功收集。此全仓发布门禁未通过，未作公开分发或发布结论，也未顺带修复该既有依赖。

## Native 与 Agent 验收边界

真实 SDK 集成使用已校验的 0.28.2 CLI daemon 和临时私有 UDS，证明官方原生绑定、拒绝结果、连续会话调用、空闲断连、取消/无重放及新连接恢复。daemon 由测试进程启动，不能替代签名 SDable Host 的 TCC 责任链；非 UI smoke 的 health 报告也未通过实际 bundle identity 检查。

本次环境未提供签名 Host 私有 endpoint 或生产 Agent 连接所需的 `SDABLE_NATIVE_CUA_SOCKET`、`SDABLE_NATIVE_AGENT_TEST_BINARY`、Claude connector/executable 配置。`native-cua-official-loop.test.ts` 与 `native-directory-sequence.test.ts` 的模块发现共报告 6 个显式 opt-in native/Agent 测试 skipped；这只证明入口可编译及发现，不证明它们执行或通过。未操作用户已有 Preview，也未借用既有会话制造验收结果。

因此 Current 保持原状，delta 保留 Proposed。实际签名 Host 的权限、窗口输入/焦点恢复/AX 引用及真实 Agent 闭环仍待独立验收；commit 仅收束本次工程改动。
