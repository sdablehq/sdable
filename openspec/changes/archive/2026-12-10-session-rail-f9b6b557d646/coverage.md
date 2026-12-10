# Scenario coverage

| Proposed Scenario | 验证入口 | 范围 |
| --- | --- | --- |
| 有无 Change 均使用同一标题样式 | `quality/cases/application/project-session-rail.page.vitest.test.ts`：`Changes Rail keeps the shared area title divider with or without Changes` | 空 Change 查询、“全局讨论”单独显示、Running 与“全局讨论”同时显示、明暗主题及 en-US；实测两侧伪元素可见且宽度相等、标题文字中点对齐整行中点 |
| 有无 Change 均使用同一标题样式 | 同文件：`Running Change 区域固定在 New Discussion 下方，滚动列表只保留其余 Change` | Running 区域标题在明暗主题与 en-US 下保持居中、无箭头及等宽横线 |
| 有无 Change 均使用同一标题样式 | 同文件：`Running 与全局讨论区域标题整行居中、无箭头且 hover 显示共享阴影` | 两个区域共用的整行按钮、无箭头、hover 阴影与居中横线 |
| 有无 Change 均使用同一标题样式 | 同文件：`project discussion title only toggles its Session group` | 点击、Enter、Space 只切换折叠并更新 aria-expanded，保留当前 Session 选择 |

## 验证记录

2026-12-10，本工作区实际执行：

- `node .runtime/sdable-tools/openspec/package/bin/openspec.js validate session-rail-f9b6b557d646 --type change --strict`：通过。
- 同一 CLI 校验 `user-interface/workspace-navigation --type spec --strict`：通过；本次未推广 Current。
- `pnpm --filter @sdable/quality exec vitest run --config vitest.config.ts --project=quality-ui quality/cases/application/project-session-rail.page.vitest.test.ts`：18 项通过（10.54s）。空 Change 页面此前断言两侧横线为 0，现改为断言 2 条可见横线，并新增左右线宽差小于 1px、标题中点偏差小于 2px 的实测。
- `node quality/run-test-plan.ts coverage`：通过并输出当前 Scenario 矩阵；本次新增 Scenario 属于 Proposed delta，未登记 Current coverage。
- `node node_modules/typescript/bin/tsc -b quality/tsconfig.json --pretty false`：本次改动文件无错误；仓库存在 11 项与本改动无关的既有类型错误（`initiativePlanView.browser.vitest.test.tsx`、`OrchestrationAdoption.browser.vitest.test.tsx`、`OrchestrationControls.browser.vitest.test.tsx`、`projectPlanEntry.browser.vitest.test.tsx`、`git-runtime.vitest.test.ts`），未在本任务处理。
- `pnpm --filter @sdable/quality typecheck`：被既有 `comment-policy` 拦截（报告仓库内多处未改动文件的既有注释），未继续执行 ESLint 与 tsc；已单独执行 tsc 取得上述结果。
- `quality/cases/application/project-session-rail.page.vitest.test.ts` 的浏览器页面验证实际编译并渲染当前 Sass 与 Rail 组件。未执行原生 App、真实 Agent / Provider 或全量发布门禁；浏览器结果不代表 Human Accept。
