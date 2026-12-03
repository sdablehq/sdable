# 已授权的删减记录

2026-11-16，用户明确要求继续删除。以下清单已执行；保留原文件名以维护前次评审链接。旧入口与配置引用检查、定向执行结果见 verification.md。

| 对象 | 拟删除内容 | 保留边界 |
| --- | --- | --- |
| `quality/checks/check-host-execution-boundaries.ts` | 单独调用 clippy-driver 的 11 组正反编译例，以及 8 组 managed 编译例；其预期仅为特定编译诊断或私有符号不可达 | 对真实 Host 源码执行的 Clippy 门禁继续保留 |
| `quality/fixtures/execution-boundaries/`、`quality/fixtures/managed-execution-boundaries.rs`、`quality/fixtures/managed-accept-boundary.rs` | 上述编译例及复制的 owner 模型，共 14 个 Rust fixture 文件；同步移除对应边界登记 | 相邻 Rust 产品行为与失败恢复测试保持原状 |
| `apps/desktop/host/build.rs`、`apps/desktop/host/src/lib.rs`、`apps/desktop/host/src/commands.rs` | 仅移除 `sdable_managed_boundary_fixture` / `sdable_managed_boundary_case` 的登记与测试模块装配 | 不改真实 Host 可见性、任务所有权和产品执行路径 |
| `quality/checks/verify-definition-confirmation-native.ts` | `SDABLE_DEFINITION_NATIVE_PREPARED_EVIDENCE`、`SDABLE_DEFINITION_NATIVE_BUILT_ARTIFACT` 及对应身份参数的读取、特定失败回执匹配、旧 App/Profile 复用与派生审计分支 | 保留全新隔离运行、原生启动/停止、真实 Agent 验证、明确支持的历史 Plan 升级路径和旧证据文件 |

删除后的代价：不再单独验证 Rust/Clippy 对这些人工编译例产生指定诊断，也不能继续从这两种特定失败现场复用旧 App。当前产品行为仍由所属模块测试证明，常规编译与 lint 继续执行。历史原生试验需要从统一准备入口重新运行；本轮不代跑用户暂停的真实 Agent 工作。

`host-task-boundaries.vitest.test.ts` 中的私有可见性、语言 must-use、移动语义和 Clippy 人工调用方测试也已删除；对应 `quality-host-contracts` project 一并移除。Catalog 定义只保留实际 Host Clippy 步骤及工程策略关联，未把这些检查宣称为产品 Scenario 通过。

原生驱动统一使用 `prepareNativePackagedApp` 准备当前隔离 App。`SDABLE_DEFINITION_NATIVE_PREPARED_EVIDENCE`、`SDABLE_DEFINITION_NATIVE_PREPARED_IDENTIFIER`、`SDABLE_DEFINITION_NATIVE_PREPARED_SHA256`、`SDABLE_DEFINITION_NATIVE_BUILT_ARTIFACT` 已退出配置接口，不再提供旧产物恢复能力。支持范围内的历史 Plan 升级入口及历史证据保持原样。

另有验证失败需要单独决定处理范围：原生命令检查报告 7 个未调用注册项；Accept/Appearance 存在测试与当前组件不一致或尚未分类的失败。没有据此修改产品命令、删除失败用例或放宽断言。本清单不将这些产品或测试修复自动纳入删减授权。
