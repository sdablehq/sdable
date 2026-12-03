# 第二批配置与数据来源验证

2026-10-15，基于第一批提交 `e7ce438fa` 施工。第二批不修改 Catalog、Current Spec 或历史 scenarioBasis。

## 实现及责任

- `quality/config/test-paths.ts` 从自身模块位置确定仓库、Desktop 和源码根；Vitest、Playwright、Catalog CLI、类型检查、冻结适配器、浏览器材料及 fixture 共用此根。冻结 Run 复制该模块后自然绑定其自身 source，未新增独立资源搜索或回退。
- `quality/config/browser-fixture.ts` 复用 esbuild、Sass 和现有 `quality/tsconfig.tests.json`。78 个 Preview spec 的 79 个入口及字符串 mock 已提取为真实 TS/TSX；另迁移 Board query、Startup dialog、Host history 与 Workspace preparation visual 入口。依赖仍由实际 workspace package 解析；不开放 stdin、nodePaths 或独立 root 覆盖。
- 邻近 fixture 工厂返回真实领域类型，缺少必需字段由编译器拒绝；未配置的动作显式失败。官方 mockIPC 的参数仍需运行期按类型收窄，未宣称字符串 IPC 命令获得全链路静态协议证明。
- Tauri Provider 的实例目录和 observation 来源提炼为 `observation-source.ts`。Provider 与 Cua fixture 读取同一来源，格式与原子写入继续由 service-runtime observation owner 负责。生产路径和持久格式不变。
- Cua SDK 与 WebDriver fixture 从不受检查的 MJS 替换为真实 TypeScript。SDK 从实际实现导入并经 esbuild 装配到临时 SDK 包；生产者使用同一类型化来源写入 observation。WebDriver 端口通过参数/环境接线，删除对 fixture 源码的字符串替换。
- 两个大型 spec 按 Preview Bundle 与 Startup 用例族拆分；Playwright 实际发现前后均为 49 条，标题一致。255 个本批 TS/TSX 源文件均低于 900 物理行，最大 775 行。
- 工具 `quality/tools/export-readme-banner.ts` 的 stdin 属于截图生成工具，不是测试入口，本批未改。历史持久格式读取器继续保留；旧 MJS 名称仅在拒绝未受检查源码的负例里作为合成输入保留。

## 编译、配置与失败拒绝

- `node quality/typecheck.ts`：exit 1，1 project failed，0 uncovered，0 untyped。全部新 fixture 与生产 owner 模块无诊断，仅保留 `desktop.vitest.test.ts:121/122` 的两处 commandId/UUID TS2345，按用户要求留第三批。日志：`.test-results/typed-all-projects.log`。
- 三组真实 browser entry 构建分别 27/27、26/26、26/26 通过；日志复制至 `.test-results/typed-browser-agent-evidence/`。这证明入口和模块解析，不等于完整浏览器行为通过。
- 临时负例继承原严格 tsconfig，实际调用 TypeScript 编译器：缺 PreviewInstance.instanceKey、缺 CuaFixtureSources.observations、缺 TauriObservation 必需字段、缺 Change.stage 均被拒绝，诊断 2741/2741/2739/2345。脚本最初误以为编译失败 exit 应为 2，实际编译器为 1；核对四个目标诊断后确认拒绝有效。临时源码已清理，未新增源码形状断言。日志：`.test-results/typed-contract-negative-proof.log`。
- `node quality/node_modules/vitest/vitest.mjs run --config quality/vitest.config.ts --project quality` 选择 typecheck、vitest-selection、vitest-execution 三文件：复查 14 passed / 1 failed，最后一处为 root 尾斜杠；normalize owner root 后仅重跑该受影响用例，1 passed / 2 unselected，117.65s。该用例实际覆盖 frozen loading、failure、cancellation、forced termination 与 report rebuild；未重复其它已通过用例。日志：`.test-results/typed-test-config-gates-recheck.log`、`.test-results/typed-frozen-root-final.log`。
- 从 quality 包 cwd 执行 Catalog list 成功，验证不依赖根 cwd。日志：`.test-results/typed-package-catalog-list.log`。
- 测试范围内无 esbuild stdin 或临时写入 TSX 入口残留；未放宽严格编译选项，未新增 @ts-nocheck。

## 实际行为验证

父级实际执行的命令和结果：

- 设置 `SDABLE_TEST_RESOURCE_HOST=target/debug/sdable-desktop` 与既有 `SDABLE_TEST_BUNDLE_WRITER_LOCK`，用 Vitest `--project quality --maxWorkers 1` 运行 fake-cua-sdk、native-channel-lifecycle、preview-startup、tauri-preview-window-management：4 files / 28 tests passed，71.03s。验证来源读取、成功、拒绝、取消与恢复；消费已有资源 Host，不把此结果称为安装 App/native UI 或真实 Agent。日志：`.test-results/typed-native-fixtures.log`。
- `node quality/cases/board-query-browser.ts`、`node quality/cases/browser/startup-test-dialog.ts` 在已准备 Chromium 材料下分别通过。日志：`.test-results/typed-board-query.log`、`.test-results/typed-startup-dialog.log`。
- 通过 `node tooling/build/src/application-build-context.ts --env test run cargo test -p sdable-desktop commands::change_history::tests::real_work_producer_serializes_materialized_pages_and_keeps_owner_failure_identity -- --exact` 生成新的 Host history JSON：1 passed / 1156 filtered。再以同一产物运行 `node quality/checks/verify-history-host-consumer.ts`：通过。日志：`.test-results/typed-history-host-producer.log`、`.test-results/typed-history-host-consumer.log`。Rust JSON 跨进程边界仍是运行期输入，保留原契约边界的显式类型转换，不伪称编译器验证未来 JSON 字节。
- Preview fixture 合约 9 passed / 1 failed：bindings admission 期望 2、实际 3，断言保留。日志：`.test-results/typed-preview-fixtures.log`。
- Preview scenario 浏览器 3 passed / 1 failed：源码直跑 preview-record 缺相邻 `previews/web/service-bundle/bundle-writer-lock`，本批未构建、复制或伪造所需 Preview 成品。正式交付目录应由既有 preview-web 材料 owner 提供；该缺口保留。日志：`.test-results/typed-preview-scenario.log`。

施工 Agent 的真实浏览器结果（不将重跑数相加为独立用例总数）：

- A 组最终三个不重叠选择 37 + 12 + 3 = 52 passed。虚构 adapter ID 改为正式 codex/claude/deepseek，显示名保留；两处 tooltip ID 预期同步。routing variant 按真实接口改为 composer，交互断言保留。
- B 组首次 43 passed / 13 failed；后续选择 35 passed / 5 failed、4 passed / 3 failed，配置修正后针对复验 5 passed。26 个 spec 的 afterAll 后测试断言区与批次起点保持字节一致。保留 12 个不同的行为失败，涉及 Composer、Definition、Capture、外链和 Preview；详情在原始日志，不据此修改产品或减少断言。
- C 组首次 47 passed / 14 failed；修正 fixture 接线后，队列/存储针对复查 4 passed，新注册用例 3 passed，workspace 最终 6 passed / 3 failed。保留 Session speed DOM detach、通知遮挡、通知历史断言及先前 queue Send 失败。补充 visual 保存与截图路径通过，“准备失败”文本断言超时；当前 Panel 不展示 runs。上述失败未完成根因调查，未宣称产品已修复。

## 覆盖、审查与边界

`openspec validate unify-test-configuration-contracts --strict --json`、quality source boundary、git diff --check 通过。Catalog diagnostics=[]；fast 20 Definitions / 1002 Scenarios / missing 0 / stale 0；full 50 Definitions / 1676 Scenarios / missing 59 / stale 10。与第一批结束相同，未刷新 scenarioBasis。因此既有 Catalog 完整基线断言仍失败，不将其标为通过。

全新 gpt-6.1-sol 独立只读 CR 完成公共配置、frozen root、真实 TSX、native observation、SDK、Host history、Runner 复制依赖及最后用例拆分审查，未发现可确认 P1/P2。审查只做人工抽查转义语义，未完成全量 AST 等价证明，未重跑全矩阵。

本批完成配置与数据来源契约收束；已有行为失败、材料缺口及第三批两处类型错误如实保留。未进行完整 Core/Host/浏览器矩阵、安装 App、真实 Agent 或发布验收。提交不代表 Current 推广、Ready、Human Accept、合并或发布。
