# 测试输入治理验证记录

状态：已完成已授权修正与最终补充验证；用户明确授权仅提交本轮修正，并保留两项范围外失败。本记录不代表 Ready、Human Accept、Current 推广、原生 App 验收或发布。

## 基础与材料

- 起点：init `77e22b08587291fc5375d129c320cf7592225636`，独立分支 `codex/test-fact-ownership`。
- 旧 Host Change 只提供问题线索，未重做已收口的 Host 执行边界工作。
- 历史 SQL/JSON fixture、provenance、已发布审计值和旧 Run 原样保留。
- 当前目标版本读取所属模块声明；完整链使用现有登记与 prepare 入口；数字相邻边界、业务 payload、失败与恢复预期仍独立断言。

## 实际执行

| 检查 | 命令或证据 | 结果 |
| --- | --- | --- |
| 干净 Core 基线 | `pnpm check -- core --workers 4 --no-report`；Run `2026-10-08T08-56-58-569Z-b77af9eb` | Core 724 passed / 22 failed / 2 skipped |
| 第一轮改动 | Run `2026-10-08T09-22-10-400Z-476fcbb6` | fixture 提炼的 Value 所有权接线编译失败；已修正，原回执保留 |
| 相邻迁移 | `cargo test --manifest-path crates/sdable-core/Cargo.toml --lib storage_compatibility::project_layout`，使用 debug=0 与独立测试产物 | 最终 28/28 passed；此前 27/28 的旧 activation 恢复失败保留 |
| 第二轮 Core | Run `2026-10-08T09-33-17-023Z-ac06139c` | 745 passed / 1 failed / 2 skipped；最后失败为 abort 测试手写链停在 7 |
| 完整 Core/Host | Run `2026-10-08T09-43-07-594Z-e2f58b05`，材料 `b955430dc7afbcc7f4f822ed6284f563aab1aab307726634c75ab0fb684d368e` | Core 746 passed / 2 skipped；Host 866 passed / 1 failed / 62 skipped；Run 保持 failed |
| Catalog 工作台初次 | `pnpm check -- test-workbench --workers 4 --no-report`；Run `2026-10-08T09-26-29-327Z-7db4def7` | 123 passed / 16 failed；同组旧 fixture 输入与目录已修正 |
| Catalog 工作台复验 | Run `2026-10-08T09-40-17-979Z-4a90f1d0` | 138 passed / 1 failed；剩余为范围外 connector 冻结缺陷 |
| 定向 Catalog/错误投影/Cua | `node --test quality/cases/catalog/repository.test.ts quality/cases/contracts/error-projection.test.ts quality/cases/scripts/stage-cua-driver.test.ts` | 24/24 passed |
| 类型检查 | `pnpm typecheck` | 13 projects / 753 sources passed |
| 工程边界 | `node quality/checks/check-quality-boundary.ts`、`node quality/checks/check-source-size.ts`、`git diff --check` | passed；没有扩大 quality 装配白名单 |
| OpenSpec | 已构建的 OpenSpec CLI：`validate guard-test-input-ownership --strict` | passed；工程 Change 使用 skip_specs，不新增产品 Requirement |
| Scenario 关联 | `node quality/run-test-plan.ts coverage` | exit 0；仅为关联检查，不作为 Scenario 已执行证明 |

完整套件通过既有 Catalog 调度；补充步骤复用同一 Definition、freezeMaterial 和 executeStep，不新增持久调度入口，也不改写失败 Run。

## 最终补充验证

一次性入口：`.test-results/verify-test-input-ownership.ts`。结果目录：

`.test-results/supplemental-test-input-ownership-2026-10-08T10-25-23-326Z/`

冻结材料摘要：`ef12429518c0cde2cc9a676034cfa2e9546b0cfff3c3cf23305abbf5283c832e`，3696 个源码文件。脚本逐文件核对 Core 与其邻近/集成测试内容和上一轮通过材料完全相同，保留该 Core 证据；其余步骤使用最终材料独立执行。

| Catalog 步骤 | 最终结果 |
| --- | --- |
| 0 runtime build | passed |
| 2 Host 全套 | 866 passed / 1 failed / 62 skipped；唯一失败仍为已知 cleanup 路径身份问题 |
| 3 Python converter | 2/2 passed |
| 4 错误传播 Node | 54/54 passed |
| 5 Host executable build | passed |
| 6 Swift indicator、Cua staging 与原生辅助协议 | 17/17 passed |
| 7 Service Bundle 与生命周期协议 | 完成 Host build 后 71/71 passed |
| 8 Tauri Preview 集成 | 13/13 passed |

step 7 的正确准备复验由 `.test-results/recheck-after-host-build.ts` 执行，独立回执为 `step7-after-build.json`，executionId 为 `supplemental-core-7-after-build`。所有 stdout、stderr、事件和逐步结果保存在该目录；第一次 incomplete 和范围外失败均保留。

## 未通过与范围界限

1. Host cleanup：`commands::change_execution::tests::compensation_removes_only_the_still_unbound_expected_workspace_and_retries_absence` 在 tests.rs:74 返回 `ManagedPathOutsideRoot`。实际路径规范化为 `/private/var/...`；此前已归集为生产路径身份缺陷，本轮未改生产行为。
2. Runner connector：`internal connector keeps adjacent runtime dependencies frozen and remaps the child binding` 在冻结内部 `.runtime/acp/pkg/index.js` 时 ENOENT。material.ts 选择单文件后直接写入未创建的目标父目录；相邻依赖要求也未由此证明。原 fixture 路径已恢复，未通过移动 fixture 掩盖。
3. 直接 Runner 定向验证曾出现 cancellation 用例读取半写入 native.json 的竞态（Unexpected end of JSON input）。最终工作台 Run 该用例通过；前次失败仍保留，不宣称竞态已修复。

2026-10-08，用户在审阅两项范围外失败和本轮验证结果后，明确选择“仅提交本轮修正，明确保留两项失败”。据此只收束本轮测试输入治理改动；不改动上述生产缺陷，也不将任何失败或 skipped 结果改标为通过。该授权仅适用于本次工程提交。

## 未验证

- ignored 的原生 App、真实 Agent、Provider、桌面权限与安装验收未执行。
- Swift helper 编译/进程测试、Rust 编译接线及 fixture 成功不能替代以上证据。
- 原生材料 helper 仅在 debug 或 test 编译；本轮没有执行独立 release profile 的测试套件。

## 验证准备错误保留

第一次补充验证将 core step 7 排在其依赖的 Host build（step 5）之前，31 个已报告 case 中 13 个因缺少构建产物失败，进程组经身份核对后终止，结果为 incomplete。该错误属于本次验证顺序，非产品回归。原记录保留；Host 构建完成后已使用同一冻结材料、独立 executionId 和回执重新执行 step 7，71/71 passed；前次 incomplete 没有重标为通过。

## 独立审查修复验证（2026-10-08）

本轮基于 4920410c5，用户授权修复独立 subagents-cr 确认的两项 P2。没有修改生产迁移、cleanup、Runner 冻结或历史 Run。全部修复位于原隔离 worktree，以独立后续 commit 收束。

| 检查 | 命令或依据 | 本轮实际结果 |
| --- | --- | --- |
| 修复前回归 | node --test --test-name-pattern 'valid interpreter options\|Catalog rejects missing interpreter' quality/cases/catalog/repository.test.ts | 0 passed / 2 failed；复现 --title 选项值误判，以及脚本参数含 --eval 时缺失入口漏检 |
| Catalog 集成 | node --test quality/cases/catalog/repository.test.ts | 10/10 passed；包含真实 Node 退出、保存回读、缺失 source/入口拒绝、CAS、重命名恢复 |
| 工作台消费路径 | node --test quality/cases/workbench/*.test.ts | 29/29 passed；真实 HTTP 执行、选择与保存路径保持 |
| 共享 Node 参数识别 | node --test --test-name-pattern 'Node test options\|overlap' quality/cases/runner/execution.test.ts | 1/1 passed |
| 相邻迁移 | env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=4 cargo test --manifest-path crates/sdable-core/Cargo.toml --lib storage_compatibility::project_layout | 从当前源码重新编译，28/28 passed；覆盖成功、失败回滚/重试、重放与重新打开；719 项被命令过滤 |
| 类型检查 | pnpm typecheck | 13 projects / 753 maintained sources passed |
| 工程边界与格式 | check-quality-boundary.ts、check-source-size.ts、修改 Rust 文件的 rustfmt --check、git diff --check | passed |
| OpenSpec | 原已构建 CLI validate guard-test-input-ownership --strict | passed |
| Scenario coverage | node quality/run-test-plan.ts coverage | exit 0；完整输出保存在 .test-results/review-fixes-coverage.log；关联不等于执行 |

修复后的本轮定向测试共 68 项通过。历史 Run 的两项范围外失败继续保留，本轮没有重跑完整 Core/Host 或 test-workbench 套件；定向通过不重标历史 Run。未执行 release 构建、真实 App 或真实 Agent 验收。Core 编译仍有原有 accept_v7.rs 未用导入和 v8 测试多余 mut 两条警告，未扩展修复范围。

参数识别的明确限度：复杂 Node/Python 前置选项不再通过猜测推断入口；显式 source 始终校验，执行器仍负责真实命令语义。已核对当前 Catalog 的普通 Node/Python 绑定均为直接入口，因此仍保有原定入口准入。迁移测试保留 v7 相邻转换断言，重放后的两次历史查询均从 current 数据库打开，不再读取独立历史副本。
