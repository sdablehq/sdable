# Ready 操作区重试占位修复

日期：2026-10-12。范围仅为共享 AcceptAction 的按需重试入口与 header/card 布局。

## 问题与责任边界

同一根因同时影响详情 header 和 Board 卡片：AcceptAction 始终挂载重试图标，非失败状态通过 visibility: hidden 隐藏，保留图标宽度与 6px 间距。现有容器尺寸分别造成 42px 和 38px 的不可见占位。两处经 ChangeLifecycleActions 复用该组件。

组件改为直接消费既有 decision.retry，仅在失败仍适用时渲染重试入口，并删除旧隐藏样式。资格、错误、查询和重试仍归 AcceptInteraction；不改变 Core/Host 状态、命令、默认按钮边距或失败恢复链。

复用 Current ready-acceptance 的失败重试要求，在 active delta 的“前置检查未完成或失败”和“后台检查保持操作区稳定”中补充入口与占位规则，未新增 Scenario 或推广 Current。

## 已执行验证

- 前端类型：`node node_modules/typescript/bin/tsc -p apps/desktop/tsconfig.app.json --noEmit --incremental false --pretty false`，exit 0。
- OpenSpec：`OPENSPEC_TELEMETRY=0 node apps/desktop/.runtime/openspec/node_modules/@fission-ai/openspec/bin/openspec.js validate align-evidence-review-contract --strict --no-interactive`，exit 0。
- 定向组件回归：将 `PLAYWRIGHT_BROWSERS_PATH` 指向本机已有 `Library/Caches/ms-playwright`，执行 `node quality/node_modules/@playwright/test/cli.js test --config quality/playwright.config.ts quality/cases/preview/accept-preflight.spec.ts --workers 1 --reporter line --output .test-results/accept-spacing-20261012`，11/11 PASS，8.3 秒。覆盖初始资格、阻断原因、失败重试、跨入口与作用域、重复点击、依据改变、不确定结果及暂停恢复；未改测试或放宽断言。
- 布局：临时内存夹具加载实际 ChangeLifecycleActions、AcceptAction、AgentIntentPreview 和生产 SCSS，仅资格 owner 使用受控状态；经浏览器观察正常、检查中、阻断、失败与点击重试恢复。header/card 的非失败状态额外占位均为 0px，失败时显示重试图标，恢复后移除。五种状态的操作组高度始终为 36px/32px，返工与验收间距均为 6px。该夹具没有业务后端，不执行真实 Accept 或 Rework。
- Scenario coverage：Catalog 定义校验通过；Current 的 ready-acceptance 37 个 Scenario 全部有绑定。active Change 169 个 Scenario 全部有 coverage 映射，含同期已提交的返工意见修复；本次只修改上述两个 Scenario 的条款与证据。

## 保留的失败与已有缺口

1. Catalog Run `2026-10-12T07-53-27-568Z-15907f3e`：测试启动时默认的冻结材料浏览器目录没有 Chromium 1234，11 项均未进入组件断言。原 Run 与失败上下文保留于 `.test-results/runs/`。
2. Catalog Run `2026-10-12T07-56-45-880Z-7ea96d93`：改用已有浏览器缓存后，材料冻结期间并发提交使 HEAD 前移，Runner 报告 `Git HEAD changed while freezing material`，完成数 0/1。随后直接运行相同的定向组件测试并通过；不得将其称为 Catalog Run 通过。浏览器缓存变量语义依据 [Playwright 官方实现](https://github.com/microsoft/playwright/blob/main/packages/playwright-core/src/server/registry/index.ts) 核对。
3. 全仓 Current 共 1622 个 Scenario，其中 33 个既有项没有测试绑定，首次全仓 coverage 检查因此失败；涉及 application-settings、application-visual-system、behavior-catalog、principle-management 与 project-management。Current Spec 与 Catalog 定义均未被本次修改，且不存在 ready-acceptance 缺项。本次记录并保留，不补造映射或扩展修复范围。

原生 App 当前没有 Ready 卡片；未重新打包或安装 App，未运行完整 Core/Host 套件、完整前端发布构建或真实 Agent。浏览器组件与受控资格证据不替代原生 App、Human Accept、Current 推广或发布。
