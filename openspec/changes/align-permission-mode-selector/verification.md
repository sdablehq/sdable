# Verification

Baseline for isolated verification: `28e5d8fa3a3530983712b18de591e3cb89b9fdf2`.

- OpenSpec: `validate align-permission-mode-selector --strict` passed.
- Scenario Catalog: `node --test quality/cases/contracts/test-catalog.test.ts` passed, 7/7.
- Strict TypeScript on the isolated final files: passed, 4 projects and 692 maintained sources.
- Browser: `composer-selectors.spec.ts`, `agent-model-selection.spec.ts`, `subagent-interaction.spec.ts` passed, 7/7. Chromium 1234 was reused from the installed Playwright cache.
- Final Sass and component render: compiled successfully; light/dark screenshots confirmed the popup above its trigger, selected value and disabled option. No page errors.
- Catalog: `node quality/run-test-plan.ts frontend-build --no-report` passed 1/1, including the configured build and output-boundary steps. Run: `2026-10-03T08-37-26-145Z-21ed6a67` in the attached permission-selector worktree.
- The Catalog froze the selector replacement before the final disabled-option color and fixture review-index input were added. Those final changes were checked with the subsequent browser run, strict typecheck and direct production Sass rendering; the native resource build was not repeated for them.
- Native select and its dedicated arrow CSS were removed; the unrelated follow-up-mode select remains outside this change.

## Retained initial failures and limitations

1. The initial shared-workspace typecheck failed at `ProjectEntry.tsx:536` because existing concurrent draft-binding edits removed `openPendingBehaviorSession` from scope. The files were not changed by this task; isolated verification excluded those edits.
2. The first browser launch could not find Chromium in the repository-local default directory. Tests were rerun with the already installed matching browser cache; no assertions ran in that failed attempt.
3. With the browser available, two existing Composer cases failed because their fixture omitted the required `evidenceReviewBySessionId` input. The touched fixture now supplies an empty index. The existing assertions remain, and all seven cases subsequently passed.
4. Runtime staging reported `missingTexts: 1` in third-party notices. The configured non-strict build passed; this change does not claim strict release-notice compliance or investigate that adjacent warning.
5. The first visual-check script used an ambiguous combobox locator matching the trigger and its hidden focus input. The script was corrected to target the trigger button; no product change resulted from that script error.

These checks use an isolated checkout and browser fixtures. They do not verify the installed native App, a real Provider approval loop, Human acceptance, merge or release.

## 2026-10-07 Agent 能力驱动权限选择

上述 2026-10-03 结果是共享选择器的历史验证，不代表本次能力行为。以下结果对应本次修改。

- 初始 Composer 基线：4/4 通过。其中旧场景要求保留不支持项并阻止提交，本次依据更新后的 delta 替换该行为断言。
- OpenSpec：`node apps/desktop/.runtime/openspec/node_modules/@fission-ai/openspec/bin/openspec.js validate align-permission-mode-selector --strict` 通过。
- Scenario Catalog：`node --test quality/cases/contracts/test-catalog.test.ts`，7/7 通过；Proposed 场景映射见 coverage.md。
- 最终浏览器：在 `apps/desktop` 下运行 `PLAYWRIGHT_BROWSERS_PATH=<已安装缓存> node ../../quality/node_modules/@playwright/test/cli.js test --config ../../quality/playwright.config.ts composer-selectors.spec.ts agent-model-selection.spec.ts --reporter=line --output <临时证据目录>`，11/11 通过。包括 Cursor/OpenCode 能力选项和初始选择、切换后的安全选择、仍支持的 Human 选择、空能力拒绝及恢复、显式 fullAccess、活动提交权限快照以及模型能力选择。
- fixture 通过生产 Session actions 的普通队列路径调用 `enqueue_session_message`，实际 IPC input 与界面有效权限一致；直接提交在空权限时被拒绝。
- Catalog：`node quality/run-test-plan.ts frontend-build --no-report`，Run `2026-10-07T07-24-11-299Z-836dcbd0`，整体 **failed**。其中 `pnpm build` 通过（严格 TypeScript：13 projects、743 maintained sources），正式产物隔离检查通过，分包门禁失败。
- 分包失败为 `desktop-RVcpfpQ_.js` 510.44 kB，超过 500 kB。已有 Run `2026-10-07T07-15-38-916Z-079d9ee4` 在仍使用旧 `agentPermissionMode = approveForMe` 的冻结源码上同样失败：`desktop-CFxl9dWy.js` 510.44 kB。只记录关联性，不扩大调查或修改分包规则。
- 最终 diff 空白检查通过。工作区包含并发任务改动，仅本次拥有的权限实现、fixture 与 delta 属于本次交付。

### 保留的失败和限制

1. 首次从 desktop 包执行 `pnpm exec playwright` 未找到该命令，尚未运行断言；改用 quality 已安装的 Playwright CLI 后运行成功。
2. 第一次扩展 fixture 未声明 Cursor/OpenCode 的可用连接，导致四个新用例未到达提交。已补齐显式 Host fixture 后通过，没有改变生产连接规则。
3. 复查发现旧 fixture 将 AssistantThread 的第四参数直接传入 Session actions，把 deliveryMode 错当成 confirmedDefinitionEventId。已按生产 ProjectEntry 的回调接线改为普通队列输入，并重新运行最终 11 项验证。
4. 额外运行 `composer-submission.spec.ts` 时，未修改的 `fixtures/builtAppServer.ts:20` 在 beforeAll 读取 `<build>/apps/desktop/index.html` 失败；一个初始化失败、其余 18 项未运行。没有修改辅助构建代码、跳过断言或将该套件计为通过。
5. Catalog 冻结源码与随后最终 fixture 接线修改分开记录：生产实现未在构建后变化，最终 fixture 已单独重跑，未把较早冻结快照称为包含后续测试改动。
6. 本次未重建或替换安装的原生 App，未运行真实 Provider Turn；浏览器 fixture 不证明原生或真实 Agent 闭环。
7. Human 已明确要求暂不处理既有分包问题，直接形成当前 Composer 改动的工程 commit，并由另一个上下文处理该问题。本次按此显式授权提交，保留 Catalog failed 和额外提交 fixture 未完成的原始结果，不改写为通过；不修改门禁、禁用 hook 或扩大修复范围。工程 commit 不代表 Human Definition 确认、Accept、Current 推广或发布。
