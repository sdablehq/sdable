# 验收摘要与按需分区验证

日期：2026-10-16。范围为本 Change 新增的 `change-workspace-presentation` 展示 delta；未将本记录扩展为共享受管操作全量成立证据。

## 实现与来源

- `AcceptanceSummary` 只读取 Host 活动执行、原验收回执和精确关联的 Action，展示进行中／未完成／失败；新恢复执行优先于旧失败，停止事实使用稳定错误身份或取消事实，不解析错误文字。
- 需求与验收页原平铺面板已移除；其步骤、错误与停止内容归入 `AcceptanceProgressContent`，由现有 `ActionExecutionDialog` 共享。`AcceptBasisChangeDialog` 继续引用同一停止控件。旧 `AcceptanceProgressPanel` 及其引用已删除。
- 查看详情绑定 Project、Change 与验收命令／回执，只改变阅读目标。停止、恢复和未知结果重读继续调用原入口；关闭和再次查看不执行业务命令。
- 分隔线、间距和摘要属于同一条件区域。未发生验收及 Done 时不保留占位；Done 到达后已打开的弹窗保留绿色完成结果直到关闭。
- `ProjectEntry` 在切换 Project／Change 时清除查看目标，并在传入弹窗时同步检查作用域。完整原生页面切换未执行；组件 fixture 和源码审查是本轮证据边界。

## 执行记录

Catalog 的 `summary.json` 与 `events.jsonl` 为运行事实；以下路径均相对仓库根。

| 命令／检查 | 结果 | 证据与限制 |
| --- | --- | --- |
| OpenSpec `validate govern-execution-progress --strict --json --no-interactive` | 通过 | 使用仓库已有 OpenSpec runtime；`OPENSPEC_TELEMETRY=0`；本次增补的五个 Scenario 保持 Proposed |
| OpenSpec `validate change-workspace-presentation --type spec --strict --json --no-interactive` 及 `validate ready-acceptance --type spec --strict --json --no-interactive` | 通过 | Current 未修改；仅有 Requirement 长度 INFO |
| `node quality/run-test-plan.ts coverage` | 退出 0 | 已逐一核对本轮五个 delta Scenario；既有 Current coverage 警告保留，不能据此宣称全仓库覆盖完成 |
| `pnpm check frontend-build --workers 1 --no-report` | 1/1 通过；3/3 步骤通过 | `.test-results/runs/2026-10-16T06-22-03-175Z-916f1add/`；包含类型检查、前端构建与正式产物边界检查 |
| `pnpm check accept-interaction --workers 2 --no-report` 首次 | admission 失败；未执行用例 | `.test-results/runs/2026-10-16T06-21-38-116Z-7b9076f3/`；与另一 Catalog 并行时 coordinator 等待共享 Service 操作超时；保留原结果，改为串行重试 |
| 同一 `accept-interaction` 命令串行重试 | 整组失败；63/66 通过、3 项既有失败 | `.test-results/runs/2026-10-16T06-24-19-799Z-f6feabec/`；`acceptance-stop.spec.ts` 7/7 和 `accept-progress-dialog.spec.ts` 6/6 均通过 |
| `git diff --check` 与 staged diff 审查 | 通过 | 仅包含本次摘要、共享详情、样式、翻译、fixture 与 Spec／验证记录 |

两个实际执行 Catalog 的源 revision 均为 `c0d77d3dad277c17d65cfb843806cae57efc7b2b`，`workingTreeDirty` 为真，运行前已冻结包含本次实现的材料。前端材料摘要为 `30da0ce2578aa0fd591e614ed4de75222eb35b3f52ba96848570308fb7e487dd`；交互材料摘要为 `7912c7300281e81c5883bf19d19641a78191e73285360648aba64f7d28484cf0`。执行后仅补充本记录、tasks／coverage 及对既有三态含义的 delta 文字澄清，没有改变行为源码或测试。

独立工作树的离线依赖安装因缺少已锁定 tarball 未完成；随后复制同仓库已有依赖作为隔离的写时复制材料，未修改依赖版本、lockfile 或目标工作区。正式构建与测试继续经既有 Catalog 执行。

## 既有失败与 coverage 限制

本次未改动 `accept-preflight.spec.ts` 或它的 basis/revision 资格 owner。以下三项与先前验证记录（内部记录未随公开源码发布） 中同名失败及现象一致；只确认相关性，不扩大调查或修复，不跳过用例或修改断言：

| 测试 | 实际结果 |
| --- | --- |
| ordinary click blocker sends no command; changed basis ends visibly without retargeting | 预期按钮 disabled，实际 enabled |
| a new visible revision rejects the old click instead of silently rebinding it | 预期依据变化诊断 true，实际 false |
| basis-change fact cannot waive a changed original acceptance basis | 预期错误列表非空，实际 0 |

`accept-interaction` 还保留四项既有 scenarioBasis 过期警告，原始内容见本次 `summary.json` 的 `limitations`：

- `sc-fde1f5c8c90380f31926cffd8acd89c8ffce47845f09bd4c3b86a3a2e5a2d6a2`
- `sc-6ab362e88cade6e1128b578413630b419a72e61fc996d6992eb8e74dca13a5a2`
- `sc-11944b5f74d6292aff289bf73d9a082051dafa991bdb95b1c83978826251d1ab`
- `sc-a017a2ee4e14dad169b3c57f0a9a4b7aa437f69a8c1dbac9777707ca93bdd1b6`

## 视觉与证明范围

已查看 360×640 浏览器 fixture 的明暗主题截图，确认状态文字、颜色、细分隔线、代码复核相邻分区与窄屏无横向溢出。图片位于交互 run 的 `playwright-artifacts/f67461c41cd8d4c726c81e81cb3ac0c2f708d0fd43a7e5e33e5bdaf23c3d19c8/acceptance-stop-summary-di-f1f45--readable-on-narrow-screens/acceptance-summary-light.png` 与 `acceptance-summary-dark.png`；它们仅展示隔离组件。

以上是实现提交 `2f12425811159f75f640e23161d94c1b334425b9` 的阶段记录，当时未推广 Current 或合并 init。原生 App、真实 Agent、真实 Git 验收效果、Human Accept、安装和发布均未执行；后续授权与推广检查见下节。此次改动没有新增 Agent 模型、工具或 Host 执行协议。

## 2026-10-16 Current 推广与 init 集成

依据 Human 后续指令“合并并推广”，复用隔离分支 `codex/acceptance-summary`。来源为 `2f12425811159f75f640e23161d94c1b334425b9`，目标 `init` 为 `c0d77d3dad277c17d65cfb843806cae57efc7b2b`。目标是来源的直接祖先，源与目标工作树均干净；已检查全部 51 个 worktree，其他未提交文件与本次范围无重叠。无需冲突整合，也未纳入其他工作树的未提交内容。

将「详情以验收摘要打开同源进度」完整 Requirement 与五个 Scenario 原文移入 [验收摘要投影当次执行状态](../../specs/change-workspace-presentation/spec.md#requirement-验收摘要投影当次执行状态)、[验收详情复用同一弹窗并隔离查看目标](../../specs/change-workspace-presentation/spec.md#requirement-验收详情复用同一弹窗并隔离查看目标)，删除对应 active delta。`govern-execution-progress` 其余五个 Requirement 继续 Proposed，本 Change 不整体归档。验收摘要局部细分隔线属于其明确按需分区；不修改通用正文装饰线规则或其他 active Change 的外壳设计。

通过既有 `reviewScenarioBasis` 与 `saveCatalog` 的 CAS／writer lease 只添加五项精确绑定与对应 basis：

- Current Scenario 从 1843 增至 1848；原有 1843 项的身份、父级文本与场景正文逐项不变。
- 既有 1853 条 Catalog 投影逐项不变；Definition 仍为 52 项，原有 149 项 needsMaintenance 保留。
- 新增五项均解析到 `accept-interaction`，可执行且 basis unchanged；精确选择的 missingScenarioIds 与 staleScenarioIds 均为空。
- 本轮实现、测试与配置相对 `2f1242581` 没有变化；前端完整构建使用上文已经通过的冻结材料证据。

### 推广材料上的实际验证

| 检查 | 结果 | 证据 |
| --- | --- | --- |
| 全部 Current／active Change 严格 OpenSpec | 114/114 通过：40 Spec、74 Change | `.test-results/acceptance-summary-promotion/openspec-validation.json` |
| Scenario coverage、原场景保留、Catalog 结构与精确绑定 | 通过；既有维护项保留 | 同目录 `before.json`、`coverage.json`、`coverage-matrix.txt` |
| `pnpm check accept-interaction --workers 2 --no-report` | 整组失败，62/66 通过；本次摘要与共享弹窗 13/13 通过 | `.test-results/runs/2026-10-16T06-57-17-238Z-aa7524fc/summary.json` 及 `events.jsonl` |
| 既有浮层动态布局单项复测 | 1/1 通过，无源码或断言修改 | `.test-results/acceptance-summary-promotion/layout-recheck.json` |
| Current、Catalog、实现与测试对应冻结材料；完整 delta 原文推广；内部链接及 diff 检查 | 通过 | 16 个相关源码／测试／Current／Catalog 文件与本次 Catalog 冻结材料一致；staged diff 仅含治理收口 |

本次 Catalog 材料摘要为 `75fdb2ca09b0d1488af069fe6aff9d8226829574728aadca455be34b1c877c1c`，源 revision 为 `2f12425811159f75f640e23161d94c1b334425b9` 加当前推广差量。运行 scope 已包含本次五项 Current Scenario 及其精确摘要；执行后只更新施工记录，不改实现、测试、Current 或 Catalog。

整组的前三项失败仍为上文已记录的 basis/revision 断言。新增一次 `dynamic checklist diagnostics resize stays stable through expansion, refresh and viewport changes` 失败：预期浮层底部不超过 390，实际 422。最小相关性检查确认被测浮层布局、fixture 与断言未改动，该 fixture 未挂载验收摘要；随后相同源码单项复测通过。根本原因尚未确认，按非阻塞波动保留证据，不扩大排查或修复，不用单项通过覆盖整组失败。复测命令为：

```sh
node quality/material-inputs/playwright-entry.ts quality/cases/preview/accept-preflight.spec.ts --grep 'dynamic checklist diagnostics resize stays stable through expansion, refresh and viewport changes' --workers 2 --reporter=json --output .test-results/acceptance-summary-promotion/layout-recheck-artifacts
```

推广 commit 形成后，仅在主工作区仍位于上述 `init` 基线且干净时执行 `git merge --ff-only`，随后核对目标 HEAD 和干净状态。Current 推广只收口本次已验证的 UI 阅读语义；原生 App、真实 Agent、生产 bundle、Human Accept 和发布仍是独立且未完成的证明范围。
