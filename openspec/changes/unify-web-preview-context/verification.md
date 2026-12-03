# Verification

## 2026-11-11 Web 画面订阅

- Strict OpenSpec 校验通过。Scenario Catalog preflight 读取 3286 条 Current Scenario、65 个 Definition、2 个 Test Set。`preview-runtime` 加上 Current 的 `切换到非当前页签` 共 111 条，5 条没有 Catalog 映射，在基线 `568a1202e` 上结果相同。新增 Proposed Scenario 的执行入口见 [coverage.md](coverage.md)。
- Typecheck 通过，13 个项目、1481 个受维护源码文件。扩大到 `preview-lifecycle.spec.ts` 与 `execution-workspace.spec.ts` 后，53 条通过、12 条失败。同 12 条在隔离的 `568a1202e` 逐项复跑失败，涉及进度对话框、历史和阻塞项。
- `node tooling/build/src/application-build-context.ts run --env test cargo test --locked -p sdable-desktop --lib preview_browser::tests::` 实际执行 7 条，全部通过。覆盖每订阅最多一帧待确认、未确认期间仍能处理 Agent 响应、只补送最新观察、结束订阅与 Worker 故障。
- `node quality/material-inputs/playwright-entry.ts preview-lifecycle.spec.ts --workers=2 --grep 'ready browser display|stream failure|queued old input|browser target|keyboard proxy blur|same browser display'` 实际执行 8 条，全部通过。
- 原生验收使用 `test` 环境构建的隔离 macOS App，独立 App 数据与临时 Git Project。`install_preview_bundle` 在环境准备时返回 `90803`，诊断为 `Component delivery has no App task receiver`。核验现有本地 Web Bundle 0.1.1 的签名、SHA-256 和大小后，离线准备隔离 App 的 Web Bundle。Tilt 安装与项目启动测试通过原生 Host 执行。Running Attempt 和讨论 Session 使用离线测试数据，Preview 启动、页面和画面投递使用真实 Host、WebView 和 Chromium。
- 原生 App 使用实际页签进入详情和截图，使用讨论栏的已有会话进入讨论。观察真实 Tauri Channel 关闭后，每处隐藏 850 ms 均收到 0 帧，页面内计数持续推进。切回收到新通道的画面，三次使用相同 `PageId`、同一个页面实例和相同未提交输入，画面 viewer 租约始终为 1。原生 Preview 停止与 App 退出完成。本地回执为 `.test-results/native-web-preview-stream/evidence.json`。
- 原生打包先于最后的 TypeScript 回调返回值类型整理与 Rust 格式化，最终源码通过上述类型、Rust 和 Playwright 检查。此轮保留 Proposed，原组合验收缺口仍见历史记录。

## 历史记录

以下原始施工记录反映 2026-10-02 交付时的状态。2026-10-03 的合并检查另列于末尾；后续通过不改写先前失败。

## 材料与结论边界

- 分支 `codex/unify-web-preview-context`，基于 `init` 提交 `0a07386f6031f954e166955afcdf224be39fd102` 的独立 worktree；主工作区并发会话流改动未带入。
- 这是外部/手工治理的代码与 Proposed delta 施工，不宣称已由 SDable 自托管完成 Definition、Run、Ready 或 Human Accept；没有合并、发布或推广 Current。
- 实现已连通 Human 显示/输入、公共 MCP 工具、同 Page Capture 和精确 Turn 接管。证据按 fixture、真实 Chromium、Rust Host 契约、真实 Codex ACP 和原生 App 分层；原生 App 组合交接仍未执行。
- 完整 Catalog 并非全绿。下面保留实际失败、跳过、未执行及局部通过；定向测试通过不覆盖其他失败。

## 实际执行

### 统一 Catalog

调用 `quality/runner/execution.ts::startRun`，`selection:"full"`、`definitionIds:["source-size","typecheck","core","frontend-build","preview-browser","native-parity","release-framework"]`、`workers:2`、`report:false`，并显式提供已安装的 `SDABLE_NEXTEST_PATH`。它使用仓库现有 Catalog、冻结材料、Runner 和原生测试发现，未添加另一套调度器。

Run：`.test-results/runs/2026-10-02T12-41-47-244Z-27da3000/summary.json`。实际 2026-10-02T12:41:47.244Z 至 13:05:54.396Z；退出 1，整体 `failed`。冻结材料 digest：`eca2916c0a3bc79ed501322f35eed28e75ccc997630e2d143c9951813ebad342`，基于上述 HEAD 与本次未提交源改动。

| 检查 | 实际结果 |
| --- | --- |
| source-size | passed |
| typecheck | passed |
| release-framework | passed，25 个已报告 case |
| Core Rust | 668 passed，2 skipped |
| Host Rust | 680 passed，2 failed，46 skipped；失败详见下节 |
| core Catalog 整体 | failed；Host 步骤失败后，后续 Node/Python/Preview integration 步骤未执行，不能计作通过 |
| native-parity | passed；仅命令/契约接线，不是原生 App 验收 |
| frontend-build | passed；包含正式前端构建、quality 隔离和 chunk 检查 |
| preview-browser | 真实 Playwright UI 用例 513 passed、44 failed、3 timed-out、3 skipped；Runner 另记录一条 step 汇总 timed-out，不能当作第 4 个超时用例；后续该 definition 的其他步骤未执行 |

冻结后最终还删除了旧 viewer effect（避免改变 native Preview 原有语义），修正新增 live 测试的回读解析，并补充 popup 过渡回归。最终对应的定向验证及构建重跑单独记录，不能说上述冻结材料包含这些后续改动。

### 定向与真实执行路径

| 命令/入口 | 实际结果和证明范围 |
| --- | --- |
| `OPENSPEC_TELEMETRY=0 openspec validate unify-web-preview-context --strict --no-interactive` | strict passed；Current 的 6 个完整 MODIFIED Requirement 保留原有 Scenario；新行为保留 Proposed |
| `node quality/run-test-plan.ts coverage`，另以 `buildCoverageMatrix` 过滤 preview-runtime | Current Preview 98 Scenario 映射无缺失；这是映射检查，不是测试执行 |
| `cargo test --manifest-path src-tauri/Cargo.toml --no-default-features --lib preview_ -- --nocapture` | 67 passed、4 ignored；包含本次 Preview 相关契约，不等同原生 App |
| 同 Cargo 入口，过滤 `control_plane::preview::web_control::tests` | 2 passed；takeover pending 阻止新工具和 Human 输入，仅释放 lease 不代表 Turn settled，可显式重试 |
| 同 Cargo 入口，过滤 `preview_browser::tests` | 5 passed；流/响应分流、退出 owner、协议拒绝、同一结构化错误与禁止输入重放 |
| `node --test src/features/projects/previewBrowser/displayPoint.test.ts` | passed；缩放与 letterbox 坐标拒绝 |
| `node --test quality/cases/scripts/release-packaging.test.ts` | 4 passed；新 owner/protocol 进入 Web Bundle 缓存身份，原发布 Catalog 保护断言保留 |
| `node quality/checks/check-preview-browser.ts` | 真实 Chromium 的同 Page 状态、最新 JPEG、滚动/拖选、中文文本、真实 copy/cut/paste 事件、held input 释放、同 URL 标签页、viewport PNG、无页面拒绝/显式恢复、实例隔离与停止通过；最终 popup 过渡复测通过：正常关闭且有邻页时不产生 unavailable，旧 popup 输入拒绝，frame/Capture 回原 Page |
| `pnpm exec playwright test --config playwright.config.ts quality/cases/preview/preview-lifecycle.spec.ts quality/cases/preview/execution-workspace.spec.ts --workers=2` | 最终 viewer effect 修正后 58/58 passed，47.1 秒；日志 `.runtime/unify-web-preview-final-ui.log` |
| `node quality/typecheck.ts` | 最终 viewer effect 修正后 passed：4 projects，665 maintained sources；日志 `.runtime/unify-web-preview-final-typecheck.log` |
| `rustfmt --check --edition 2024 --config skip_children=true`，仅本次 21 个 Rust 文件 | passed；未进行仓库级格式化 |
| `git diff --check` | passed；最终 staged 再检查 |

真实 Provider 命令：显式设置 `SDABLE_CODEX_ACP_CONNECTOR` 与 `SDABLE_CODEX_EXECUTABLE` 后执行：

```sh
cargo test --manifest-path src-tauri/Cargo.toml --no-default-features --lib agent_runtime::web_preview_live_tests::codex_acp_web_preview_keeps_one_page_across_human_and_agent_turns -- --ignored --exact --nocapture
```

该测试由真实 `AcpHost`、已认证 Codex CLI、ACP connector 与 BrowserWorkers 执行，两轮使用同一 Provider Session。Human 随机前缀未放入 Agent prompt；第一轮观察并追加，Human 再追加，第二轮重新观察并追加；独立 worker 回读严格检查完整值，Capture 校验同一 PageId。第二次实际执行 1 passed、0 failed、0 ignored，85.64 秒；日志 `.runtime/unify-web-preview-agent-live-retry.log`。这不是正式 App 的生产 Preview 工具租约包装或 Human Capture admission 的组合验收。

首次真实 Provider 运行失败保留在 `.runtime/unify-web-preview-agent-live.log`：两轮完成后，新测试把 MCP `### Result` 后的说明一起解析成 JSON。最小真实 MCP 探针确认结果格式后，仅修正测试：直接返回字段值并截取结果区段，保留完整值/PageId 断言；未改写业务结果或弱化断言。

### 环境准备中的失败

- Run `2026-10-02T11-58-12-243Z-b5aa30f4` 在执行前缺少 `cargo-nextest`。后来定位到已有安装并显式指定路径，没有修改 Runner 或安装新版本。
- Run `2026-10-02T12-04-07-198Z-a4e18784` 与 `2026-10-02T12-07-50-175Z-94f1733b` 在冻结本 worktree 的单一 `node_modules` 外链时拒绝链接越界。只把本次创建的链接换为独立 CoW 依赖副本；该准备步骤没有改变依赖版本或冻结检查；后续基线试跑的依赖目录副作用另列于下。
- 最终前端单项 Run `2026-10-02T13-04-09-485Z-3ae4227e` 与完整 Run 并发时，准入返回 `Timed out waiting for the Service operation`。0 case 执行，不能计作构建失败或通过；后续顺序 Run `2026-10-02T13-18-44-273Z-f142a7c9` 在最终实现上 passed（13:18:44.273Z—13:19:50.844Z），digest `8692d89e688d4a76189f9ee01f66306408e34cf6d052d2408b4955a523f2f8ec`。日志 `.runtime/unify-web-preview-final-build-retry.log`。

### 最终实现补验与副作用记录

- popup 正常关闭的真实探针先复现两条过渡 unavailable（页面关闭与 MCP 身份证明暂未跟上）。最终 owner 在有存活邻页时仅作废旧 frame/target；只对这一正常关闭中的 Page proof lag 使用 1.5 秒重试窗口和 50 ms 间隔，保留既有 MCP 单次超时，不重试输入或其他错误。真实 Chromium 全路径与 Node 类型检查通过；最后一页关闭仍不可用。
- 最终 owner 上再次执行上述真实 Codex ACP 命令：1 passed、0 failed、0 ignored，107.90 秒；日志 `.runtime/unify-web-preview-agent-live-final.log`。实际 staged `browser.mjs` SHA-256 为 `ebbe94e144f7c471d96cbb95a7999ee325971629fb92ae4a08198555510d0bca`；MCP `0.0.80`，其自有 Playwright `1.63.0-alpha-2026-08-31`，没有用根目录另一版本的对象注入 MCP。
- 最终 OpenSpec strict、Current Preview 98 场景映射、6 个 MODIFIED Requirement 的原 Scenario 保留检查均通过；最终命令 parity 为 170 commands /174 typed calls。行为源冻结后仅更新这些验证记录与任务标记。
- 一项已发生的验证副作用：临时基线的 node_modules 外链指向主工作区，`CI=true pnpm` 因而重建了主工作区的依赖目录。只读核对主目录 package.json/pnpm-lock.yaml 无 Git 改动，且两者与基线 hash 分别相同（`a8139b6e3e9275a1995a83630888a9e9bb1085836fb24340e939e50e68d67d47`、`3d8c1108a541d4ed7a212e90d3debcfc9d25c7c0f89990a75781457175cdd432`）。不能宣称主目录完全未被触碰。已停止该外链用法，只将本次创建的基线外链换为独立 CoW 依赖副本；没有再次重装主目录或改动其源文件。

## 保留的失败与最小相关性核对

1. Host `agent_runtime::context_mcp_tests::service_schema_catalog_round_trips_through_production_mcp_transport`：`context_mcp_tests.rs:175:55` 对 None unwrap。隔离的原始 HEAD 上精确执行同一测试，exit 101、0 passed/1 failed，719 filtered；相同位置和 panic。基线测试/模块文件 hash 匹配 HEAD 对象；仅补齐 ignored 基线目录的已 stage 资源链接，没有改生产源码或断言。
2. Host `storage_maintenance::tests::malformed_application_json_keeps_parse_cause_through_maintenance_refusal`：`storage_maintenance/tests.rs:59` 的 sources 数量断言。现象与既有 `openspec/changes/consolidate-storage-and-unify-upgrades/closeout-verification.md` 的保留问题一致；按已知问题规则未重复调查或修复。
3. 修改过签名 fixture 的 4 条 UI 失败（下表中的 preview-capture-deletion 两项、session-execution-feedback 两项）已在隔离原始 HEAD 上逐项复现。基线记录 `.runtime/unify-web-preview-baseline/.test-results/playwright/results.json`（首次核对 2026-10-02T12:18:15.566Z）；后来代表性复跑可能替换该通用结果文件，原始 4 项现象和标题保留于本记录。
4. 其余完整 UI 失败只做与本次浏览器入口的有限相关性判断；未逐项证明都是基线问题，不修复错误投影、Board/query fixture、Settings 或其他无关模块。代表性基线核对：`change-workspace.spec.ts` 的 Creation discussions 用例、`change-description-openspec.spec.ts` 的 missing OpenSpec 用例，分别使用 `CI=true pnpm exec playwright test --config playwright.config.ts <file> -g <title>` 精确执行，均在原始 HEAD 复现同类通知遮挡点击失败。后一个 fixture 已实现 query_changes，不能把该项归因于缺少这个命令。未发现这些样例指向新 browser 命令；没有定位所有其他失败的根因，也未断言其全部属于基线。

完整 UI 非通过用例清单（不含 step 聚合项）：

| 文件 | 用例 | 状态 |
| --- | --- | --- |
| `appearance.spec.ts` | approval, think tools, reasoning and unknown tools keep their own visible facts | failed |
| `change-description-openspec.spec.ts` | missing OpenSpec keeps Description and does not invent an empty validated plan | failed |
| `change-description-presentation.spec.ts` | deleted and own changes are excluded while eligible stages remain | failed |
| `change-description-openspec.spec.ts` | workspace shrinks right then left and restores narrow rail access | failed |
| `change-workspace.spec.ts` | Creation discussions show object prompts and ordinary New Session stays neutral | failed |
| `chat-capability-views.spec.ts` | Definition stages, inline Capture and navigable outcomes share the brand boundary | failed |
| `change-workspace.spec.ts` | creation restores all local fields across Chat and existing Detail, and explicit exit discards them | failed |
| `change-workspace.spec.ts` | Board preserves 240px stages and reachable cards at 1600px | failed |
| `change-workspace.spec.ts` | Board preserves 240px stages and reachable cards at 1000px | failed |
| `change-workspace.spec.ts` | Board preserves 240px stages and reachable cards at 700px | failed |
| `definition-confirmation.spec.ts` | confirmation rejection is visible and the same choice can be retried | failed |
| `definition-confirmation.spec.ts` | rejected customization retains the Human text and never becomes approval | failed |
| `change-workspace.spec.ts` | creation service selection: selected | failed |
| `definition-confirmation.spec.ts` | actual submission hook keeps parent confirmation card mounted for approval rejection | failed |
| `change-workspace.spec.ts` | creation service selection: empty | failed |
| `definition-confirmation.spec.ts` | actual submission hook keeps parent confirmation card mounted for customization rejection | failed |
| `change-workspace.spec.ts` | creation service selection: rejected | failed |
| `definition-reference-links.spec.ts` | external links retain application on failure, retry, keyboard and middle click | failed |
| `change-workspace.spec.ts` | creation service selection: cancel | failed |
| `entity-read-projection.spec.ts` | repeated Change view navigation renders recorded facts without checks or extra project reads | timed-out |
| `preview-capture-deletion.spec.ts` | read failure without deletion remains visible | failed |
| `preview-capture-deletion.spec.ts` | failed deletion keeps the capture and reports the failure | failed |
| `project-git-refs.spec.ts` | Git refs load asynchronously, remain selected and recover after read failure | failed |
| `project-session-rail.spec.ts` | Board and Rail share an identity mark and link the exact Change on hover and focus | failed |
| `readable-evidence-review.spec.ts` | automatic detail waits for a failed Board first page and resumes after retry | failed |
| `readable-evidence-review.spec.ts` | human proof and executing presentation | failed |
| `project-opening.spec.ts` | registration failure remains in the original management consent | failed |
| `session-execution-feedback.spec.ts` | idle admission publishes before provider response and leaves subsequent sends available | failed |
| `readable-evidence-review.spec.ts` | human proof and attentionIdle presentation | failed |
| `session-execution-feedback.spec.ts` | revision refresh and failure preserve detail DOM; switching identity hides it | failed |
| `readable-evidence-review.spec.ts` | human proof and attentionStopped presentation | failed |
| `readable-evidence-review.spec.ts` | human proof and attentionExecuting presentation | failed |
| `readable-evidence-review.spec.ts` | human proof and ready presentation | failed |
| `readable-evidence-review.spec.ts` | Running target editing is reachable beside the Description in Plan | failed |
| `settings-dependencies.spec.ts` | uninstalled details have no permissions and install and uninstall recover | failed |
| `settings-closeout.spec.ts` | zh-CN: an install failure keeps a working same-page retry | failed |
| `settings-closeout.spec.ts` | zh-CN: installed Bundle menu manages authoritative directory and preserves failed uninstall | failed |
| `settings-closeout.spec.ts` | en-US: an install failure keeps a working same-page retry | failed |
| `settings-closeout.spec.ts` | en-US: installed Bundle menu manages authoritative directory and preserves failed uninstall | failed |
| `tool-details.spec.ts` | structured details preserve raw values and failure diagnostics | failed |
| `tool-details.spec.ts` | reasoning stays neutral while tool lifecycle remains visible | failed |
| `user-input.spec.ts` | multiple questions and custom answers require completion and survive save failure | failed |
| `user-input.spec.ts` | structured form preserves typed false and numeric answers and retries failed saves | failed |
| `workspace-projection-lifecycle.spec.ts` | workspace without Accept reconciles terminal changes and keeps cards navigable | timed-out |
| `workspace-settings.spec.ts` | Workflow failure retains logs and explicit retry refreshes authoritative readiness | timed-out |
| `workspace-settings.spec.ts` | unified form keeps footer order, saves dotenv and preserves identity after default failure | failed |
| `workspace-settings.spec.ts` | workspace renders loading before delayed data and retries failed reads | failed |

## 旧产品路径与未验证范围

- `ExecutionPreview` 的 iframe、`previewFrameRevision` 重载、`previewRoute` Capture 参数、`PreviewRuntimeManager::capture` 新开浏览器路径和产品 `capture.mjs` staging/校验入口已移除；新 worker 只在启动时创建其 context/Page，Capture 使用 `fullPage:false`。
- `scripts/preview-capture.ts` 的两个消费者均为 `quality/cases/preview/preview-scenario.spec.ts` 离线 fixture；它不再 stage 到产品，不是兼容运行通路。
- 旧无版本 Web worker 明确拒绝，需要更新 Web Bundle；不静默回退。App 与 Web Bundle 的配套发布尚未进行。
- 原生组合验收未执行：当前环境没有 Host-owned `SDABLE_NATIVE_CUA_SOCKET` 和 `SDABLE_TEST_RESOURCE_DIR` receipt；本 worktree 缺少完整 Preview Host/Service bundle、签名 catalog/key 等原生准备材料。未伪造这些前提或使用普通 App 的个人数据目录。
- 真实系统 IME 候选窗、App 系统剪贴板、原生输入体验/性能、生产 Host 的 takeover 超时和在途 Provider 请求、Capture admission、Service stop 完整组合仍待验收。真实 Chromium、fixture 和真实 ACP 不替代这些证据。
- Current 不推广；没有改变原生 Cua 语义、没有合并/发布，也没有推断 Human Accept。

## 2026-10-03 合并检查

### 范围与整合

用户明确授权合并统一 Web Preview，先保留此前 UI 失败供后续处理。本轮不修复该批 UI 问题，也不推广 Current 或推断 Human Accept。

初始施工提交为 `239a664b2c04846eaf40d0a26567264717a825c9`；目标 `init` 在检查时为 `c736665d1d68f144475b5afa3dfa1cc1f6fbfe4b`，两个工作区均干净，共同基点为 `0a07386f6031f954e166955afcdf224be39fd102`。先在本次独立 worktree 整合目标分支的 7 个后续提交，解决 5 处文件冲突，再以合并提交收束并向 `init` 快进。Git 提交与分支状态单独验证，不将其计作原生验收或发布。

- Browser worker 同时保留共享 Page/View 和主分支的持久 `ResourceScope`，复用 `protocol_command/spawn_protocol`；先通知各 owner 关闭，再通过 `close_helpers/run_settled` 确认整组结算。
- Web 容器探测使用 App-owned `container_resource::adapter_path()`；未恢复 `service_web`、产品 `capture.mjs` 或旧 iframe/route Capture 路径。
- Bundle 校验与打包同时保留新 browser owner/protocol 和主分支的资源适配器职责；界面返回值同时保留新的 Preview 控制字段和 Evidence Review 会话投影。
- Current Preview Spec 没有改动；两个 Proposed delta 的共享页面、输入权和资源结算语义保持各自责任边界。

### 已执行的集成验证

| 检查 | 实际结果 |
| --- | --- |
| `pnpm typecheck` | passed；4 projects，676 maintained sources |
| `node --test quality/cases/scripts/release-packaging.test.ts` | 4 passed |
| Playwright：`preview-lifecycle.spec.ts`、`execution-workspace.spec.ts`、`evidence-review-rail.spec.ts`，2 workers | 61 passed，47.6 秒 |
| OpenSpec strict：`unify-web-preview-context` | passed |
| Current Preview Scenario coverage | 98 场景，0 unmapped；映射不等于执行 |
| `CARGO_INCREMENTAL=0 cargo test --manifest-path src-tauri/Cargo.toml --no-default-features --lib preview -- --nocapture` | 106 passed，0 failed，10 ignored；日志 `.runtime/unify-web-preview-merge-rust-retry.log` |
| 同 Cargo 入口，过滤 `resource_owner` | 18 passed，0 failed；内部子进程的 1 项 probe 不重复计数；日志 `.runtime/unify-web-preview-merge-resource-owner.log` |
| 刚刚编译的 Host 测试产物执行真实 Codex ACP 精确用例 | 1 passed，0 failed，100.16 秒；日志 `.runtime/unify-web-preview-merge-agent-live.log` |
| Catalog `source-size`、`native-parity` | 各自 passed；所属 Run 后因磁盘耗尽中断，不能称该 Run 整体通过 |
| Catalog `frontend-build`：清理空间后重试 | passed；生产构建、产物边界、bundle chunks 3 个步骤全部通过；Run `2026-10-03T05-21-21-492Z-b7cb5c7c` |

真实 ACP 命令使用已成功编译的同一 Host 测试产物 `target/debug/deps/sdable_desktop_lib-dfb10f1353884893`，并显式提供既有 `SDABLE_CODEX_ACP_CONNECTOR`、`SDABLE_CODEX_EXECUTABLE`：

```sh
target/debug/deps/sdable_desktop_lib-dfb10f1353884893 agent_runtime::web_preview_live_tests::codex_acp_web_preview_keeps_one_page_across_human_and_agent_turns --ignored --exact --nocapture
```

该运行继续验证同 Page 的 Human 输入、两轮真实 Agent 操作、独立回读和 Capture 身份；不代替原生 App 的生产 IPC/租约/admission、系统 IME 或剪贴板组合验收。

### 环境失败与恢复

- 首次 Rust 编译在测试执行前因新 App-owned `.runtime/resource-adapters/sdable-preview-host` 尚未生成而退出。执行仓库 `node scripts/build-app-runtime.ts` 后准备通过；日志 `.runtime/unify-web-preview-merge-prepare.log`。其中 notice summary 为 `missingTexts:1`，未执行 strict release 验收或扩张修复。
- Run `2026-10-03T05-00-13-822Z-b74b97ce` 缺少 Runner tool 定位，0 case 执行。后续使用此前已安装的 `SDABLE_NEXTEST_PATH`，没有安装或替换工具。
- Run `2026-10-03T05-02-56-841Z-8fa2b96a` 中 source-size/native-parity 已通过，磁盘耗尽使后续构建与结果持久化未完成；原始 Run 保留失败/未完成，后续 Runner 按既有恢复机制标记 coordinator 中断。
- 同时 Rust 曾因 incremental query cache 写入 `ENOSPC` 退出，没有测试通过记录。确认 Git 忽略、无构建进程/打开文件引用后，仅回收本 worktree 的 `target/debug/incremental`，以 `CARGO_INCREMENTAL=0` 重跑后得到上述 106/18 项通过。
- Run `2026-10-03T05-13-07-397Z-00843a8a` 的隔离 Swift 链接也遇到 `ENOSPC`。本轮另回收了确认闲置的本 worktree `runtime/preview-host/.build/arm64-apple-macosx/release` 中间产物，保留已 stage 的适配器、源码和全部报告。对 Rust deps 的清理尝试在删除前因本机 Python API 不可用终止，未删除该目录；随后用户完成额外空间清理，可用空间恢复约 25 GiB，再通过原 Catalog 入口重试。

- 清理后的 Catalog 重试于 `2026-10-03T05:21:21.492Z` 开始、`2026-10-03T05:25:25.838Z` 结束，`state: finished`、`outcome: passed`。材料摘要为 `1f69ea5afd4c65b6caa8f1c27d4c393efaa10075aa0404c673016fded91f2f56`，回执位于 `.test-results/runs/2026-10-03T05-21-21-492Z-b7cb5c7c/summary.json`；日志 `.runtime/unify-web-preview-merge-build-retry.log`。本结果仅覆盖所选构建定义，不能改写此前完整 Catalog 的失败或补足未执行的原生验收。
