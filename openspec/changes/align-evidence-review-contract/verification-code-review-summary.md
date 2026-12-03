# 详情代码复核摘要验证（2026-10-12）

本轮落实本会话确认的视觉方案：需求与验收顶部、R Tabs 之前，自 Running 起持续显示；弱化标签、正文大小结论、文字查看入口、浅色底部分隔线。属于 active delta 实现，不代表 Current 推广、原生证明、Human Accept、合并或发布。

## 原因与统一边界

原有详情将复核入口放在每条 R 的 Evidence 内容内，没有 Change 层持续可见的代码结论。没有 R 或尚无记录时无法提供稳定起点；直接用目录第一页首条记录还会把分页和新 reviewer 活动误作当前正式结果选择。修复位于 Host 读取投影与详情组合边界，不改 Core 复核、R 满足、Ready 或 Accept 规则。

Host 在历史分页之前复用 `EvidenceStore::completed_review_for_input` 选择当前正式结果，复用实际 Turn 和已有 applicability 计算活动与适用性，向现有 `ReviewPage` 增加 `codeReview` 和 `reviewInProgress` 两个只读投影。没有当前结果时按 active delta 的当前活动、当前输入最近记录、最近历史记录次序呈现。没有新持久字段或平行结果选择权威。

前端复用 `EvidenceReviewScope` 与已有读取 hook；`EvidenceReviewPopover` 是原 reviewer 浮层提炼出的共同实现，原 reviewer 入口与新增摘要使用同一内容、读取失败、重试与 R 导航路径。`ProjectEntry` 将摘要置于 verification 之前，摘要不依赖 R、Evidence 或 selectedAttempt 的数量与是否已读取。Draft 不出现；Cancelled 仅在存在 Attempt 或已进入 Running 的事实时出现。

## 实际执行

| 验证 | 结果与证据 |
| --- | --- |
| Host 所属模块 | `node tooling/build/src/application-build-context.ts --env test run cargo test --manifest-path apps/desktop/host/Cargo.toml --no-default-features --lib commands::evidence_review::presentation::tests -- --nocapture`：6 passed，0 failed。覆盖 Core 结果选择、跨页稳定、新活动、代码通过但 R 否定、失败与中断恢复、历史与未知适用性。 |
| 共享 UI 与摘要 | 在 `apps/desktop` 目录，通过 `quality/node_modules/.bin/playwright` 与 `quality/playwright.config.ts` 执行 `evidence-review-result.spec.ts`、`evidence-review-entry.spec.ts`：17 passed，0 failed。浏览器使用本机已安装的 Chromium 1234。 |
| UI 具体范围 | 无 R 的 Running/Ready/Done/运行后 Cancelled、Draft 隐藏；正式代码结果与 R 独立；历史、未知、失败、中断、重新复核；精确 review 身份、分页、失败重读与跨 Change 迟到响应；390px 明暗主题、无外框/底色/图标、1px 分隔线、Escape 与焦点恢复；读取不发送业务命令。 |
| Catalog | Run `2026-10-12T11-02-35-057Z-d09347d3`：typecheck、frontend-build、openspec passed。构建含质量边界和 chunk 检查。change-history-browser 的 Node 用例 18 passed，Playwright 步骤未启动；整批结果保留 failed，不宣称整组通过。 |
| active delta | `OPENSPEC_TELEMETRY=0 node apps/desktop/.runtime/openspec/node_modules/@fission-ai/openspec/bin/openspec.js validate align-evidence-review-contract --strict --no-interactive`：valid。176 个 active delta Scenario 映射无遗漏；七个新增 Scenario 均在 coverage.md 有 owner、实际层级与待验边界。Catalog 结构检查为1622个 Current Scenario、49个 Definition、2个 Test Set；同时保留40项 needsMaintenance 目录事实，本轮未改 Current 或 Catalog，不清理无关漂移。 |
| 实际详情组合的补充 fixture 观察 | 使用现有 Vite test fixture `evidence-long`，经真实 `ProjectEntry` 展示“代码复核 · 尚未复核”。摘要 y=253.39、height=48，R Tabs y=317.39，相隔16px；键盘进入需求与验收后可见。为浏览器夹具明确补入空服务 readiness 与 Tauri 事件注销桩；后台旧夹具错误仍保留。此项不是原生或真实 Agent 证据。 |

## 保留的失败与未验证范围

- 首次 Catalog Run `2026-10-12T10-59-22-395Z-5b05323b` 在冻结期间发生本轮测试选择器修正，报告 `Source changed after freeze copy`，0/4 executed；没有复用该次失败为通过证据，文件稳定后重新执行。
- 首次直接 Cargo 调用因缺少应用构建配置被 build.rs 拒绝，改用正式构建入口。新增 Host 测试先暴露 `SessionId` 必须从 String 构造，以及测试误把复核 status 当作 R 汇总结论；最终按 Core 既有代码结论语义修正 fixture，仍明确断言 R approvedCount 为0，未改产品规则或删除独立性断言。
- 首次浏览器调用的仓库内默认 Chromium 路径不存在；改用本机同版本缓存。完整三个文件尝试为17 passed、1 failed、6未执行，失败发生在既有 `builtAppServer.ts` 读取 `apps/desktop/index.html`，实际桌面构建输出为根 `index.html`，尚未进入新增整页断言。保留该检查及失败，不修改无关构建夹具。
- Catalog 的整组浏览器步骤从仓库根运行 `pnpm exec playwright`，报告 `Command "playwright" not found`；独立从桌面目录调用已安装的 quality Playwright 完成上述17项。该既有入口问题只记录，本轮没有改 Catalog、Runner 或依赖。
- 原生 live 定义需要 `previews/tauri/.runtime/stage/preview-tauri/cua-driver`，本机缺少该文件，live 开关与 native Node 配置也未设置。未启动原生/真实 Agent 全链，保留待验任务。当前 UI/Host 证据不替代该边界。
- 保留编译中的既有 unused/dead-code 警告，不顺带修改无关 Core/Host 文件。
