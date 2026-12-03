# Scenario coverage

| Proposed Scenario | 受影响实现测试 |
| --- | --- |
| 活动摘要优先展示当前状态、异常与已观察工具动作 | `ModernToolActivity.browser.vitest.test.tsx` 检查窄窗口展开工具组的缩进、长命令截断及详情读取 |
| 共享时间栏按 Turn 身份定位 | `NativeTurnTime.browser.vitest.test.tsx` 覆盖普通输入、手动命令、自动推进与委派共享同一间距，以及仅有输出的历史窗口、运行状态与原生时间优先；`AssistantThreadWindow.browser.vitest.test.tsx` 覆盖普通输入与 Steering |
| 当前公开摘要标题更新已有状态 | `ReasoningSummary.browser.vitest.test.tsx` 覆盖 Codex 对照标题、原位展开、相邻工具、后续活动接管和终态撤下 |
| 公开摘要按普通输出铺开 | 同一浏览器套件覆盖连续仅标题摘要无残留、共享 Markdown 明细与答复复制 |
| Reasoning disclosure survives history and interruption | 同一套件与 `DefinitionFailureReading.browser.vitest.test.tsx` 覆盖历史与失败，`ReasoningSummaryLong.browser.vitest.test.tsx` 覆盖有界读取与重试 |
| 公开摘要不随过程块收起 | 同一摘要浏览器套件与 `presentation/reasoningSummary.vitest.test.ts` 覆盖摘要正文随过程开合、结束后工具封面、顺序和答复复制（沿用 Current 的 Scenario 名称） |
| 摘要追加与过程折叠遵守 Steering 边界 | `ReasoningSteering.browser.vitest.test.tsx` 和 `SequentialTextRanges.browser.vitest.test.tsx` 覆盖原位分段及读取 |

## 2026-11-15 执行证据

- OpenSpec 对本 Change 执行 `validate render-reasoning-summary-as-activity --strict`，通过。
- 定向执行 Vitest 的 Desktop Chromium、Desktop Node 和质量契约项目，共 12 个测试文件、64 个用例通过。包含当前状态交接、历史、失败、中断、折叠、复制、分段及多字节长范围的失败重试。Catalog 契约随该批次通过。
- 执行 `node quality/run-test-plan.ts coverage` 成功生成 Current 矩阵。Current 中公开摘要及 Steering 的两个既有场景仍显示无 Catalog 定义，本差量使用上表记录 Proposed 的实际执行覆盖。
- Desktop 应用 TypeScript、源码尺寸检查和 `git diff --check` 通过。首次仓库级检查在两个项目中报告 `apps/desktop/src/types/cleanup.ts:1` 的既有 TS2835。经授权独立修复后，重跑 `node quality/typecheck.ts` 通过，覆盖 12 个 TypeScript 项目和 1506 个受维护源文件。
- 真实 Codex CLI 使用登录态在仓库外以只读临时会话执行一个无工具的计算问题。该轮正常结算，本次展示解析器从 1 个实际公开摘要中提取 1 个标题，正文为空，符合仅标题的展示条件。原生 Sdable 打包 App 连接真实 Provider 的端到端渲染未执行，浏览器回归使用受控输入。


## 2026-11-15 Codex 桌面对照

- 人工提供的 Codex Desktop 运行截图显示两个连续状态：「Preserving summary body」仅为弱化标题，「Refining steering projection」作为相邻活动的封面，可展开同一位置下的读取和搜索动作。
- 隔离 Sdable 原生 App 打包并启动到项目页。另用独立 macOS WebKit 窗口重放截图里的同一条用户消息、说明、标题、文件读取及搜索，直接使用生产 AssistantThread、聊天样式及受控测试输入。已实际检查仅标题、标题与工具展开、完成后标题撤下与单一过程入口；完成态以本地回放与 Codex 安装包活动筛选逻辑为依据。Codex 本机 UI 控制受限，参考画面来自人工截图。未在独立 Sdable 中与 Codex 桌面端各发一轮真实 Provider 请求做端到端比对。
- 14 个定向测试文件、75 个测试通过，包含截图中的标题文案、相邻工具顺序、箭头位置、竖线、无重复「已思考」、分段、补读及错误恢复。OpenSpec 严格校验、Scenario Catalog、12 个 TypeScript 项目与源码尺寸检查通过。
