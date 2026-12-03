# 实施与验证记录（未收口）

记录时间：2026-10-02。工作分支：`codex/preview-resource-ownership`；基线：`0a07386f6031f954e166955afcdf224be39fd102`。

本记录对应用户授权的新方案实施，代码位于独立 managed worktree。以下通过项仅表示所列证据层；Current 推广、Human Accept、合并、发布及原生 App、真实容器 VM 与绑定 Agent 的端到端验收尚未完成。最新批次见文末，首次批次的失败保留历史事实。

## 已实施的责任边界

- Host 的 `resource_owner` 持久保存所属 Project、Attempt / 启动测试、Service、generation 与进程出生身份；在用户命令获准执行前登记，复用既有写入 lease。重复请求读取同代事实，过期 ticket 不得观察或关闭新代。
- Bundle 保留配置解释、Shell Setup / Start、readiness 和运行观察；最终回收改经 Host 资源接口。Bundle 写入的 observation 不决定资源是否结算，旧 `settled.json` 也不能单独释放占用。
- 同一 Host owner 汇合 Service、Tilt / worker、浏览器和原生控制 helper。一个 helper 的身份错误保留整组未结，同时继续关闭身份有效的独立 helper；未确认清理的运行仍占用其 Bundle。
- macOS 平台适配器随 Host 打包，接收运行根与容器实例身份，在进程关闭后验证并清理所属临时实例。Bundle 继续拥有容器配置解释；适配器不接收任意清理脚本，也不清除共享 store 或其他实例。
- Registry 通过唯一活动安装记录选择材料；旧目录只在明确来源导入或未结材料操作中处理。升级前和既有独占使用锁内复用同一占用查询；发布后退役失败保留新版身份并允许重试。
- Settings 的列表与详情升级入口持续显示占用或读取失败原因，复用 Host invalidation 回读；无关 Bundle 资格保持独立。旧页面直接提交仍由 Host 再次校验。
- 新建资源 owner 与安装记录使用各自 v1 格式并登记存储所属包。既有无版本 / managed-v1 process 来源与旧 manifest 目录按真实生产者字段解析，不制造虚假的 v0→v1 数字迁移链。

这些边界的行为权威仍是本 Change 及协调的 [配置 delta](../clarify-preview-runtime-configuration/specs/service-configuration/spec.md)。实现和 fixture 不能替代 Spec 成立或 Human 决定。

## 卸载语义决策（已确认并实现）

首次实施检查时，[Current](../../specs/managed-component-delivery/spec.md) 与当时本 Change delta 的原句都是：

> 清理失败时 SHALL 恢复原安装并呈现可操作诊断

新 Registry 已将活动身份放在独立记录中，旧卸载只删除材料目录，因此回归测试仍观察到 `installed=true`。不能只删除活动记录让断言通过：递归删除发生部分成功后，简单 rename 无法兑现“恢复原安装”。

用户于 2026-10-02 确认作为产品原则的方案是：**活动身份移除前失败保留原安装；移除后材料清理失败保持未安装，并保留可重试的材料清理任务。**

该原则已记入 docs/refactor/product-principles.md，并先更新本 Change delta、design、tasks 与 coverage。Current 尚未推广；下述首次批次失败保留历史事实，后续实现与复验单独追加，不能以语义确认代替完成验收。

## 首次实施批次的实际执行结果

### Rust 与 Host 契约

执行入口包括：

```sh
cargo test -p sdable-desktop --no-default-features --offline --lib resource_owner
cargo test -p sdable-desktop --no-default-features --offline --lib service_bundle
cargo test -p sdable-desktop --no-default-features --offline --lib bundle_usage
target/debug/deps/sdable_desktop_lib-e3ba611fe0042fba <module-filter> --nocapture
```

实际编译发现了 749 个 Host lib 测试。使用独立 worktree 的 APFS 克隆依赖与编译缓存；本机临时 profile 仅将 `sdable-desktop` 的 dev/test debug 设为 0、incremental 设为 false，不修改产品 profile。该临时配置不进入交付。

| 执行过滤范围 | 结果 | 本地日志 |
| --- | --- | --- |
| resource_owner | 18 通过 | `.runtime/resource-owner-tests-final.log` |
| service_bundle | 9 通过 | `.runtime/service-bundle-tests-final.log` |
| bundle_usage（含响应投影） | 5 通过 | `.runtime/bundle-usage-tests-final.log` |
| preview_provider | 5 通过 | `.runtime/final-preview_provider.log` |
| preview_bundle | 31 通过、1 失败、1 ignored | `.runtime/final-preview_bundle.log` |
| preview_browser | 3 通过 | `.runtime/final-preview_browser.log` |
| native_preview | 17 通过、3 ignored | `.runtime/final-native_preview.log` |
| resource_import | 3 通过 | `.runtime/final-resource_import.log` |
| workspace_tilt | 20 通过、4 ignored | `.runtime/final-workspace_tilt.log` |
| container_resource | 2 通过 | `.runtime/final-container_resource.log` |
| storage_maintenance::runtime | 1 通过 | `.runtime/final-storage_maintenance-runtime.log` |
| commands::preview_lifecycle | 6 通过 | `.runtime/final-commands-preview_lifecycle.log` |
| startup_test_resources | 2 通过 | `.runtime/final-startup_test_resources.log` |
| commands::startup_test | 3 通过 | `.runtime/final-commands-startup_test.log` |
| commands::preview_runtime | 1 通过 | `.runtime/final-commands-preview_runtime.log` |

表中过滤可能重叠，不将其相加为独立测试总数。ignored 原生路径未执行。唯一剩余 Registry 失败为 `signed_catalog_controls_candidate_refresh_upgrade_and_uninstall` 的 `!removed.installed`，原因见卸载决策。早期的旧 settlement fixture、路径规范化差异和 staging 目录断言失败均保留过原始日志，修正后以上最新结果通过；它们不再列为未解决问题。

### TypeScript、Settings 与错误通路

- `tsc --noEmit --incremental false -p tsconfig.app.json`、`tsconfig.node.json` 与 `tsconfig.tests.json` 已通过（由所属协作批次执行）。
- 资源客户端 process-group 2 项、本机执行 3 项、环境 / 错误诊断 18 项、legacy storage-maintenance 10 项以及 native-cleanup 9 项定向检查通过。它们是不同时间的执行批次，不与下项简单累加。
- 最终 observation / Tauri 回归使用 `SDABLE_TEST_RESOURCE_HOST=target/debug/sdable-desktop`、`SDABLE_TEST_BUNDLE_WRITER_LOCK=target/debug/bundle-writer-lock` 执行：window-management 11 项；native-channel 加 opt-in 原生文件共 6 项通过、6 项 SKIP；Preview startup / native / application-identity 18 项通过。六项 SKIP 不属于真实 Agent 证据。
- 错误边界定向检查 22 项通过，日志 `.runtime/error-boundary-final.log`。删除了只锁定源码调用写法的三条断言；保留实际生产者、传递和消费者的错误契约。
- Settings 中英文占用 / 读取失败用例 4 项通过，中英文旧页面升级回查用例 2 项通过。直接使用 `node_modules/.bin/playwright test --config playwright.config.ts quality/cases/preview/settings-closeout.spec.ts --grep <对应标题>`；属于浏览器 fixture 层。

### macOS 适配器实测

`node scripts/build-preview-web.ts` 成功，最终构建日志 `.runtime/resource-adapter-build-final.log`。对实际生成的适配器执行临时文件系统验收，`.runtime/platform-resource-cleanup-check.json` 记录 5 项通过：

1. 打开 backing file 的进程存在时拒绝结算并保留实例。
2. 释放文件后删除所属实例，共享 store 与另一个实例保持。
3. 重复清理幂等。
4. 符号链接实例拒绝清理并保留链接目标。
5. 非法实例身份拒绝。

该实测发现并修复了 `lsof` 有输出但退出 1 时被旧逻辑误判为空闲的问题。现在任何输出或异常退出都不能证明可删除；只有正常退出 1 且无输出时允许清理。本次没有启动 VM，因此上述结果不证明 Containerization VM / 宿主退出后的完整释放。

### Catalog 完整入口

```sh
node quality/run-test-plan.ts core --workers 1 --no-report
node quality/run-test-plan.ts preview-browser --workers 1 --no-report
```

- Core run `2026-10-02T09-15-26-137Z-ae6e53c7`，材料摘要 `15a9d7116add28de2e1e535aac7204c666554916078933a37b1bd406969eaa09`：**失败**。第一步 `build-app-runtime` 的 Swift 冷构建在 `CCryptoBoringSSL/.../trust_token.cc.o` 返回 `No space left on device`，后续 Core / Host 测试没有执行。不能把定向测试替代成完整套件通过。
- 只在确认该 run 已结束且没有编译进程使用后，清理了该 run 新生成的 Swift `.build`；冻结输入、summary、stdout、stderr 与事件均保留。随后更新本记录也遇到 ENOSPC；确认已有文档完整、没有编译进程、lsof 未发现占用且目录被 Git 忽略后，仅删除本工作树已完成的 runtime/preview-host/.build 缓存，恢复约 0.9 GB 可用空间。源码、已生成的平台适配器、所有 run 日志和验收产物保留。没有清理原 checkout 或用户数据。
- frontend-build 使用相同的运行时构建前置步骤；受剩余磁盘空间阻塞，本次完整前端构建**未执行**。已通过的类型检查不等于构建通过。
- Browser run `2026-10-02T09-18-59-261Z-69ec1577`，材料摘要 `8315756381ffac26a37864a9c11cabee480b5d2b39bb1e48dc87d01e13458f49`：**失败**。Playwright 实际记录 557 个 case：507 passed、44 failed、3 timed-out、3 skipped；Catalog 另记录一个 step 级 timed-out，所以 summary 的 timed-out 计数为 4。不能将 step 汇总与 case 混算。后续 browser 检查步骤未执行。该 run 使用冻结材料，最后的 Rust occupancy fixture 规范化修正发生在冻结后；浏览器结果不能证明这一后续 Rust 改动。

### 浏览器失败记录（未扩大修复范围）

本轮没有证明这些失败在基线必现，不称其为已知基线问题。仅按文件归集实际失败 / 超时，未展开相邻模块根因调查。完整标题、断言、截图和 trace 留在对应 run 的 cases 与 playwright-artifacts。

| 文件（quality/cases/preview） | 失败或超时数 |
| --- | --- |
| appearance.spec.ts | 1 |
| change-description-openspec.spec.ts | 2 |
| change-description-presentation.spec.ts | 1 |
| change-workspace.spec.ts | 9 |
| chat-capability-views.spec.ts | 1 |
| definition-confirmation.spec.ts | 4 |
| definition-reference-links.spec.ts | 1 |
| entity-read-projection.spec.ts | 1 |
| preview-capture-deletion.spec.ts | 2 |
| project-git-refs.spec.ts | 1 |
| project-opening.spec.ts | 1 |
| project-session-rail.spec.ts | 1 |
| readable-evidence-review.spec.ts | 7 |
| session-execution-feedback.spec.ts | 2 |
| settings-closeout.spec.ts | 4 |
| settings-dependencies.spec.ts | 1 |
| tool-details.spec.ts | 2 |
| user-input.spec.ts | 2 |
| workspace-projection-lifecycle.spec.ts | 1 |
| workspace-settings.spec.ts | 3 |

Settings 的 4 项失败分别是两种语言下安装重试后 error-notification 未消失、卸载后 dialog 未关闭；新增占用与升级回查用例通过。其余观察到的表现包括错误通知遮挡点击、SCSS loader 缺失、可见文本 / 数量不符；现有证据不足以将它们归并为一个根因。

### Spec、coverage 与静态检查

`guard-preview-bundle-uninstall`、`clarify-preview-runtime-configuration`、`encapsulate-tilt-supervision`、`unify-managed-process-execution` 的 OpenSpec strict 校验均通过。Current Spec 未改。

既有 Catalog 读取 / 校验返回 `diagnostics=[]`：39 definitions、2 test sets、1548 个 Current Scenario，其中 1512 executable，36 needsMaintenance / missingTests。本次未扩大范围修复这 36 项；Catalog 未将 Proposed Scenario 冒充 Current。新增定向测试仍接入既有 Core / browser 入口，72 个拟议 Scenario 的逐条计划和本次证据映射见 [coverage.md](coverage.md)。

Source-size 检查通过，默认上限 1000，三项中央登记的声明式例外未放宽。资源实现按生命周期、协议 helper、OS 身份和历史来源拆分。最终复查 diff --check、source-size、三份实施文档的内部链接均通过；Catalog 再读 diagnostics=[]。只有两份 i18n 声明式词典超过 900 行，仍在已有中央登记范围。该批次检查时 Current 未改、暂存区为空，临时 Cargo profile 已移除。

## 支持与未验证范围

- 历史来源测试保留字段、payload 与来源身份，证明精确解析、重复导入、拒绝未知来源及保留原件；来源 fixture 按旧生产者格式构造，尚未取得真实用户生产记录样本。不得据此宣称完成真实生产迁移验收。
- 没有用已安装 SDable App 对真实用户 Project / Bundle 进行升级或卸载。缺包后重启 Host、停止 / 删除，以及另一个真实 Preview 不受影响的完整原生链尚未执行。
- 当前没有可调用的 SDable Agent 工具连接；真实绑定 Agent 的 status / stop / 升级后首次启动尚未执行，普通 fixture 和子 Agent 声明不能替代。
- 原生控制进程 owner 已纳入整组回收；AgentConnection 的窗口恢复 presentation hook 仍依赖 Bundle 内容。缺包时恢复曾隐藏窗口的原生行为未验证，Host 没有足够持久事实可据此重建窗口状态。本次未额外发明窗口恢复控制面。
- Preview 配置重新冻结、完整应用退出 / 删除、全部并发故障点仍需在磁盘及原生环境就绪后完成端到端验证。
- 编译存在 9 条 warning（含新增模块未用导出和存量未用路径），未以仓库级清理扩展范围。

## 当前收口条件

卸载失败语义及其实现、Host 投影、Settings 重试和故障恢复专项验证已完成。完整 Catalog 的实际失败仍保留，未通过的 browser 范围以及原生 App、真实容器 VM 与绑定 Agent 证据尚未收口。与本次目标无关的失败只记录，不改断言或跳过检查；实现提交仅收束已验证的工程差量，不能将这些缺口转写成通过或推广 Current。

## 原则确认后的文档校验

用户确认后，四个相关 Change 的 OpenSpec strict 校验再次通过；本 Change 62 个与协调配置 10 个 Scenario 合计 72 个，验收计划覆盖三项新增卸载场景。产品原则及相关文档内部链接、staged diff 空白检查通过。本次原则文档提交不包含尚在复验的产品代码，也不把首次批次的失败改成通过。


## 原则确认后的实现与复验

卸载现在复用 Registry 的唯一安装记录和既有 `MaterialOperation`：在一个持久提交中令 `active=None` 并登记 `Retiring` 材料，然后清理。提交前失败不改材料；提交后清理失败投影 `installed=false`、`cleanupPending=true`，保留结构化诊断。`retry_preview_bundle_cleanup` 只恢复已登记的退役操作；没有未结操作时只返回当前事实，不能从旧页面卸载后来安装的版本。Settings 的列表、详情、清理状态与重试动作消费同一 Host 投影。

未引入第二队列、另一套安装状态或任意清理脚本。最终结算写入失败、失败诊断持久化失败及不确定提交后的复读失败继续保留主错误和 `handlingErrors`；重启恢复保留首次已持久错误身份。

| 验证 | 实际结果与边界 |
| --- | --- |
| Registry 全过滤复验 | `cargo test -p sdable-desktop --no-default-features --offline --lib preview_bundle`：35 通过、1 ignored，日志 `.runtime/uninstall-registry-io-tests.log`。本批用命令级 `--config` 保持之前仅针对 sdable-desktop 的 debug=0 / incremental=false，不创建临时 Cargo 配置文件。 |
| 真实文件清理失败 | active 版本内的受保护子目录令实际 `remove_dir_all` 失败；前一版本已清、当前材料已移到本操作 retired 目录、活动身份保持空。重新打开和启动恢复保留同一 errorId；恢复权限后显式重试、幂等及 stale retry 均通过。替换了早先只用损坏 manifest 制造失败的测试触发方式。 |
| 新增清理 UI | 两种语言的 cleanup failure 和 stale cleanup retry 共 4 项通过。精确检查卸载确认框关闭、待清理事实保留、重试失败诊断、成功恢复安装入口及保留后来安装的版本。 |
| 既有占用 / 升级回查 | 两种语言的 occupied actions 和 rejected upgrade 共 4 项通过；完整 Settings 文件中再次通过，unknown occupancy 也通过。 |
| 完整 Settings 文件 | `playwright test ... settings-closeout.spec.ts --workers 1`：20 通过、4 失败，`.runtime/uninstall-settings-full.log`。不将定向通过扩大为全文件通过。 |
| 四项失败的基线对照 | 由 Git `fe4de760671fae6a7925f814cbdd65bc045d78be` 导出隔离源码快照，使用同一锁定依赖，仅运行这四项；全部复现相同断言和实际值：error-notification 期望 0 / 实际 1，dialog 期望 0 / 实际 1。`.runtime/uninstall-settings-baseline.log`。该 Git 提交仅增加原则文档，生产源码仍为本任务实施前版本。未修复、删断言或跳过这些既有失败；也不据此判断其他 browser 失败为基线问题。 |
| 错误契约 | module-errors、error-projection、response-i18n 共 26 项通过，`.runtime/uninstall-error-contracts.log`。 |
| TypeScript 全仓检查 | 首次发现资源回执 type import 将 Node 进程模块带入浏览器工作台。将已有 ResourceTicket / ResourceContext 提取到所属资源协议的纯类型文件并迁移全部消费者后，`node quality/typecheck.ts` 通过：4 项目、665 个维护源码，`.runtime/uninstall-typecheck-verified.log`。没有放宽 tsconfig。 |
| Spec 与静态边界 | 四个相关 Change strict 校验、Scenario coverage、source-size 与 diff --check 通过。Current 未改；声明式例外未放宽。 |

完整构建复验使用独立冻结材料。Core run `2026-10-02T11-21-35-373Z-526cfef2` 的材料摘要为 `26500f7383e82ff9f6f21728c99a1f6822d4577949cda1fceca462f5d447b9a1`，最终结果为 **failed**：runtime 构建通过，Core 库 668 通过 / 2 skipped，Host 704 通过 / 3 失败 / 45 skipped。Catalog 合计 1373 passed 包含一项构建步骤，不是纯测试数。Host 步骤失败后，后续 Node、Host executable build 和 Preview integration 步骤没有在此 run 执行。冻结后补齐纯类型消费者、强化文件系统故障 fixture、修改前端构建预算，以及适配下述两个旧 fixture；后续专项复验单独记录，不宣称旧冻结摘要包含后续改动。

前端构建首次复验在源码冻结阶段遇到仍在修改的 UI 测试文件，没有执行编译；第二次被正在运行的 Core 执行锁拒绝，也没有执行构建。保留 runs `2026-10-02T11-14-40-607Z-50f345b7`、`2026-10-02T11-26-33-606Z-aace54e1`。后续串行执行完整构建，不改 Runner 的锁或冻结规则。

新 Host 平台适配器在冻结材料中的冷构建实测为 220.209 秒，超出前端完整构建原先的 180 秒预算。该构建现在包含新增的平台编译工作，因此只将 frontend-build 的执行预算改为 600 秒、内存声明改为与 Core 相同的 2048 MiB；全部构建、产物边界与 chunk 检查保留。`node quality/run-test-plan.ts frontend-build --workers 1 --no-report` 的 run `2026-10-02T11-48-23-341Z-6107da97` 最终 **passed**，三个步骤均通过，执行耗时 318432 ms；材料摘要 `2c0fed0cea518a8b3f0e7d2e1bef883ddef7af2abdd47978e4b3f2b469e0f917`。


### Host 失败归集及基线对照

| 失败 | 证据与处理边界 |
| --- | --- |
| `service_schema_catalog_round_trips_through_production_mcp_transport` | fixture 仍读取不存在的源码 entry.mjs，并发送旧 Service protocol 1。改为实际 entry.ts / protocol 2，显式校验 Bundle envelope 和 unavailable 后继续原 stdio MCP templates / schema 断言；不改生产协议或放宽断言。 |
| `current_tilt_owner_retains_entire_run_after_service_settles` | fixture 只写旧 settled.json，不能证明新的资源 owner 已结算。改用对应 orchestration generation 的真实 Host prepare / stop，并保留 Service 释放、Tilt 持有整组、Tilt 停止后释放的三段断言。 |
| `malformed_application_json_keeps_parse_cause_through_maintenance_refusal` | 未改的 storage_maintenance/tests.rs:59 断言 diagnostics.sources 数量至少 2 失败。隔离原基线 fe4de760 源码、相同依赖及命令级 profile 单独执行后复现完全相同断言；日志 `.runtime/uninstall-storage-baseline.log`，0 通过 / 1 失败。确认该失败在本任务实施前存在，未扩展修复。 |

基线实验只执行上述单项；不据此宣称整套基线通过，也不把其他 browser 失败归为基线问题。当前代码的 Host executable 重新构建通过，日志 `.runtime/uninstall-host-build-final.log`；该非测试构建报告 24 条 warning，与前述 lib-test 的 9 条属于不同编译范围，未修改无关路径消除 warning。


### 最后适配批次与边界审查

- MCP 生产 stdio 测试族 4 通过，Tilt ownership 测试族 9 通过，分别记录在 `.runtime/uninstall-context-mcp-final.log` 与 `.runtime/uninstall-tilt-ownership-final.log`。这两项先前失败已在当前源码复验；未重新声明先前冻结的完整 Core run 为通过。
- 使用当前重新构建的 Host executable 执行 Service / Provider Node 组：69 通过、1 失败，`.runtime/uninstall-service-protocol-final.log`。唯一失败是 Provider 写入锁 fixture 仍调用已明确拒绝的旧 remove 路径；该 fixture 改以保留的 releaseComputer 操作证明相同 runtime-wide 写入排他，保留等待和成功断言，并补充真实响应及 stderr 诊断。单项复验 1 通过，`.runtime/uninstall-provider-writer-lock-final.log`；不把这次单项复验说成重跑了完整组。
- 本次涉及的 native channel、window management、directory、错误诊断、native cleanup、发布打包及 desktop invoke 契约合计 46 通过、5 skipped，`.runtime/uninstall-changed-boundaries-final.log`。5 项依赖原生环境的用例未执行。
- Registry 的最终只读 owner 审查未发现阻塞问题：活动选择只读唯一安装记录，旧目录扫描限定于明确导入；签名、归档 hash、解包协议和 manifest 核验仍在原责任入口；只有 staging 发布与本操作 retired rename，旧 rename-back 路径已删除。该审查不是额外运行证据。

上述结果支持本次工程提交；完整 browser 失败、原基线存储断言失败，以及原生 App / VM / 真实绑定 Agent 的未验证范围继续保留。本次没有修改无关失败断言、缩小 Catalog 选择器或提升 Current。


最终提交检查：四个 Change 的 OpenSpec strict、Scenario coverage、最后修改的 tests TypeScript 项目、65 个本次 Rust 文件的 rustfmt --check、source-size 与更新文档链接均通过。暂存审查包含 124 个本任务文件；发现新纯类型文件末尾多余空行后只修正该处格式，随后 staged diff --check 通过。超过 900 行的改动文件仅为已有中央登记的两份 i18n 声明式词典。Current Spec、临时编译 profile、验证日志、缓存和原 checkout 均未纳入该实现提交。
