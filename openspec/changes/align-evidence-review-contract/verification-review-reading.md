# 复核与证据阅读层级：范围、映射与验证

> 2026-10-15 后续 Current 推广：复核与证据阅读的完整条款已局部移交 Current，准确范围、43 个场景、缺口和集成证据见统一推广记录。下文日期对应原阶段记录，其余差量继续 active，历史失败与未验证层级不改写。

状态：2026-10-15，代码实施、定向验证与独立审查完成；按用户明确授权保留已记录失败，仅对本次范围完成工程提交。先同步 Proposed delta，不推广 Current。

## 问题归集与责任边界

| 归组 | 现象与触发 | 证据与原因 | 统一处理 |
| --- | --- | --- | --- |
| 摘要归属 | 代码摘要平铺、缺摘要用同一作者占位；R 结论是无可见标题的正文 | ChangeCodeReviewSummary 与 ChangeVerification 直接输出通用 evidenceSummary | 代码 info 有值才显示；R 明确复核结论；E 明确证据摘要，保留真实提交者／复核者边界 |
| 操作与枚举 | 长文入口类似正文，类型和来源辨识度弱 | DisclosureSummary 具备原生展开语义；旧 tag 仅有弱底色和次级文字，没有边界；完整页面中局部样式仍不足以区分操作、静态 tag 与正文 | 复用 native details 与全局 token，常驻箭头、动作文字、hover／focus；中性 tag 保留静态语义 |
| 原件两步阅读 | 展开原始材料后再点完整数据 | RequirementEvidenceTabs 同时挂载 EvidenceExcerpt 与 onView 原件按钮 | 删除中间 preview owner，单次打开 EvidenceOriginalDialog；继续复用 useEvidenceOriginal 的身份、错误、重试与迟到围栏 |

共同数据边界不变：Core/Host 提供 R 三态、summary 与当前 Binding，UI 只组织阅读；不新增业务状态、提交字段、持久格式或 Human 决策。

## Scenario coverage

表内地址由 capability、Requirement、Scenario 唯一确定；映射存在不等于运行通过。

| Capability | Requirement | Scenario | 实施与验证入口 |
| --- | --- | --- | --- |
| change-workspace-presentation | Requirement 以 Content 与 Evidence 组织 | 阅读和折叠需求 | ChangeVerification；生产组件与完整页面观察 |
| change-workspace-presentation | Requirement 以 Content 与 Evidence 组织 | 切换四类证据 | RequirementEvidenceTabs / EvidenceOriginalDialog；原件组件验证 |
| change-workspace-presentation | Requirement 以 Content 与 Evidence 组织 | 按需查看证据理由 | 证明说明／复核理由原生折叠；键盘、展开文字与归属检查 |
| change-workspace-presentation | Requirement 以 Content 与 Evidence 组织 | 未复核需求仍保留相关证据 | 未验证 R 与现有 Binding 页面状态检查 |
| change-workspace-presentation | Requirement 以 Content 与 Evidence 组织 | 原件只需一次打开并可恢复阅读 | 单次打开、错误／重试、焦点与迟到读取组件验证 |
| change-workspace-presentation | Requirement 以 Content 与 Evidence 组织 | 全部 R 状态在窄屏保持可见 | 窄屏与明暗主题页面观察 |
| change-workspace-presentation | Requirement 以 Content 与 Evidence 组织 | 切换 R 和 E 保留审阅现场 | 既有组件选择、展开与草稿验证 |
| change-workspace-presentation | Requirement 以 Content 与 Evidence 组织 | 一个 Evidence 在不同 R 下反馈不同 | 既有不同 Binding 反馈检查 |
| change-workspace-presentation | 详情持续展示代码复核摘要 | 代码结论与需求结论独立 | ChangeCodeReviewSummary；代码状态与 R 状态独立 |
| change-workspace-presentation | 详情持续展示代码复核摘要 | 紧凑摘要与键盘阅读 | codebase.summary 有值／缺失、hover／focus、详情读取 |
| change-workspace-presentation | 枚举事实使用固定紧凑标记 | 读取类型与来源枚举 | 中性枚举 tag 页面观察 |
| change-workspace-presentation | 枚举事实使用固定紧凑标记 | 历史材料没有短摘要 | 代码无 info、R 无占位、E 显示无 |
| trusted-evidence-candidate-gate | 证明先解释结论再展示技术材料 | 阅读一个绑定 | 先读 R 结论／E 摘要，代码摘要按需读取 |
| domain-content-presentation | Evidence 按类型共享内容与明确阅读方式 | 四种类型的摘要与完整阅读 | 完整材料单次入口；复用原件渲染与读取 owner |

## 实际验证与独立审查

所有命令均在本次独立工作树执行。用户允许不执行端到端测试；下列浏览器测试以生产 React 组件和受控 IPC 为边界，不是端到端业务流程。完整应用页面使用 Vite 源码与生产样式，不等同于重建安装版 Tauri 或真实 Agent。

### 已通过的定向验证

- `readable-evidence-review.spec.ts`：4/4。真实 R 三态与摘要、跨 R Binding 反馈、缺摘要语义、鼠标/键盘选择、外层实际滚动与独立展开、集中返工草稿、原件单次打开、Escape 和焦点返回。
- `evidence-original.spec.ts` + `evidence-review-result.spec.ts`：13/13。按需加载、失败/重试/重开、owner/hash 变化后的迟到成功和失败隔离、四类完整内容、图片缩放/Escape/焦点、代码 summary 有值/缺失与 hover/focus、正式结果身份和读取恢复。
- `execution-workspace.spec.ts` 的 6 个受影响用例：6/6。四类原件与失败恢复、R 内容及证据独立折叠、Binding 限制/反馈归属、阅读返回后的返工草稿、窄屏三态、键盘证明说明和唯一意见入口。最后一项摘要定位适配后单独重跑通过。
- `node node_modules/typescript/bin/tsc -b apps/desktop/tsconfig.app.json`：exit 0，生产前端及其引用类型项目通过；不替代下面完整仓库类型检查的失败。
- 两个 Change 的 `openspec validate <change> --strict --no-interactive`：均 valid。使用已有 1.10.0 CLI，`OPENSPEC_TELEMETRY=0`。Current 未改动。
- 本轮 14 项受影响 Scenario 地址、完整阅读 coverage 的 109 项唯一地址、本轮新增/修改链接与 `git diff --check`：最终校验通过；仅表示映射/格式完整，不能解释为 109 项行为通过。

浏览器命令：

```sh
# 仓库根目录
PLAYWRIGHT_BROWSERS_PATH=<本机已有 Playwright 浏览器目录> node quality/node_modules/@playwright/test/cli.js test --config quality/playwright.config.ts readable-evidence-review.spec.ts --workers 1
PLAYWRIGHT_BROWSERS_PATH=<本机已有 Playwright 浏览器目录> node quality/node_modules/@playwright/test/cli.js test --config quality/playwright.config.ts execution-workspace.spec.ts --grep 'evidence tabs show|R and E switches preserve|proof reason expands|each Evidence owns|narrow R tabs|requirement content and evidence' --workers 1
# apps/desktop 目录：保留既有 fixture 的 resolveDir 约定
PLAYWRIGHT_BROWSERS_PATH=<本机已有 Playwright 浏览器目录> node ../../quality/node_modules/@playwright/test/cli.js test --config ../../quality/playwright.config.ts evidence-original.spec.ts evidence-review-result.spec.ts --workers 1
```

原断言适配记录：本轮先出现 Markdown 软换行与 `innerText` 不同，以及加入“证据摘要：”后原整段精确文本定位失配。最终分别验证 24 行阅读内容与精确 Source 原文、完整带标题的摘要；没有删去内容正确性或归属断言。旧预览 owner、`mode=preview/full` 协议、截断正文和第二个“查看完整数据”入口均退役，外层阅读状态继续由独立回归证明。

### 完整页面观察

在隔离工作树启动 `node ../../tooling/build/src/application-build-context.ts --env test run pnpm exec vite --host 127.0.0.1 --port 1437`，打开 `?scenario=evidence-long`。旧 fixture 缺少服务就绪、runtime、启动诊断和日志响应，以及 Tauri event unregister stub；只在浏览器会话临时补观察所需响应，并设置该 fixture 的 R 三态、Binding、摘要和原件返回。未修改生产 Host 或原有 fixture 文件，也不把模拟结果当成真实业务材料。

主 Agent 实际观察生产页面：1280×900 浅/深主题、640×900 窄屏；主题通过现有外观 Settings 切换。复核结论和相关证据同级归属于当前 R；未复核仍能读 E；tag 有 1px 中性边界；折叠动作、展开文字及入口可见。原件一次打开；图片放大后第一次 Escape 仅关闭放大层并回到图片入口，第二次关闭原件并返回 R 下原按钮；页面无横向溢出。实际返回检查以 `.evidence-dialog` 为范围，页面还存在独立 Preview dialog，不能用全部 dialog 数量推断原件关闭。

截图保存在本次工作树 `.test-results/review-reading/`：`light.png`、`expanded.png`、`original.png`、`dark.png`、`narrow-dark.png`。这是源码/fixture 层视觉与交互证据。旧 fixture 的重复 Change key、窗口能力及未覆盖响应限制继续保留，不修复无关生产路径。

### 未通过及未验证范围

1. Catalog `node tooling/build/src/application-build-context.ts --env test run node quality/run-test-plan.ts frontend-build --no-report`：失败，Run `2026-10-15T08-52-16-057Z-9b73ddb1`，材料 `131053152bfa57aa94b47e97ce689b312ab8a639409fb2d3ceaf69fb7ed2b648`。停在仓库类型检查，未运行生产打包/产物边界/chunk 检查。该 Run 属于施工中间材料；后续删除不可达样式、适配测试和完善文档，未把此 Run 记作最终材料构建通过。`apps/desktop/src/lib/desktop.test.ts:121,122` 的 `request` 不符合 UUID 字面量类型；`quality/cases/contracts/settings-startup.test.ts:7` 与 `setup-guide.test.ts:18` 的旧对象缺 `OpenSpecRuntimeStatus.checks`。这些文件及对应类型/调用声明与 HEAD 相同，与本次差异无重叠，未修复。首次材料冻结还因主树依赖符号链接失败；改用独立依赖副本后取得上述实际类型结果。初次单独 `tsc -p` 缺引用项目产物，随后按正式项目引用顺序 `tsc -b` 通过，未修改配置。
2. `node quality/checks/check-source-size.ts`：失败于未改动的 `apps/desktop/host/src/lib.rs:658` 的既有 `include!`。本轮拥有的行为文件均未触发 900/1000 行门禁；未放宽规则。
3. Current Scenario coverage：1742 个当前地址，1635 个具可执行映射，107 个缺映射，129 个需要维护。Current 与 Catalog 未修改，因此这些结果同样存在于 HEAD；不将 coverage 登记当作实际运行，也不扩大为修复任务。本次 Proposed 地址单独精确校验。
4. 额外共享外观用例 `domain-content-appearance.spec.ts --grep 'keyboard controls|zh-CN dark 14px'` 实际选中 1 项（该文件字号矩阵为 12/18）；在 apps/desktop 运行时，旧 Sass `apps/desktop/src/styles/app.scss` 相对路径与 bundle 的 app cwd 约定冲突，beforeAll 失败，未执行断言；随后的 server.close 也因未创建 server 失败。相关 setup 路径与 HEAD 相同，本轮仅删除四处已退役的 `mode=full` 参数，未扩修 setup。此前 23 项通过数不包含此项。
5. 未执行完整 Core/Host、端到端业务流程、安装版原生 App、真实 Provider/Agent、发布门禁；未推广 Current、未改变 Ready/Accept。

### 独立审查与收束

按用户要求，两位 `gpt-6.1-sol` subagent 均使用独立上下文只读审查：一位核对 Spec/状态/摘要/Binding 归属，另一位核对生命周期/原件/键盘焦点/响应式/旧入口退役；首轮及最终增量复核均 0 findings。主 Agent 实际页面验证及测试如上。提交只包含本次 Spec、实现、验证适配和本记录。用户于 2026-10-15 明确选择“保留这些失败，仅提交本次改动”，据此完成有限范围的工程收束；上述失败及未验证范围原样保留，不通过修改无关断言、跳过门禁或重标结果制造通过。

首轮严格校验在基线与本分支均发现本次触及的完整 Requirement 缺少 Current 场景身份“不同意证明结论”。仅将既有集中返工场景恢复该身份并同步两份 coverage 地址，保留原 delta 的所有行为正文，未恢复旧按钮或修改返工实现。

最终链接检查只针对本轮新建记录及新增/修改的链接；既有 coverage 指向历史 `.test-results/preview-test-consolidation-20261006/host-tests.log` 等生成证据，未随隔离工作树复制，原链接和历史记录保留，不伪造文件或改写旧结果。
