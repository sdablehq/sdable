# 验证记录

日期：2026-09-29。施工使用外部 Codex 开发工具；没有创建或推进 SDable 生命周期事实。

## 复现与修复

- 最小复现输入是标准 GFM 任务语法；预处理未改变原文，解析每项只产生一个 disabled checkbox。
- 修复前运行：
  `node node_modules/@playwright/test/cli.js test quality/cases/preview/markdown-task-lists.spec.ts --grep 'task markers light-400-20' --workers=1 --reporter=line --output=.test-results/markdown-task-list-before`
  结果：1 项失败，实际 `list-style-type: disc`，期望 `none`。trace 与错误上下文位于该独立输出目录。
- 最终实现由 `components/ui/markdown.scss` 统一任务项的标记、正文预留空间和 checkbox 尺寸，两条渲染入口接入同一作用域。没有替换解析器、修改 Markdown 或添加交互状态。
- 首轮修复后，既有文档浏览器用例 4 项及新用例中的混合列表、状态更新 2 项通过；尺寸矩阵的 4 项因测试误把 UI 基线字号当作聊天的实际字号而失败。聊天原有字号比例使 20px 基线对应约 23.33px 正文。断言改为以各区域实际正文尺寸检查方框，同时保留方形、最小可见尺寸、几何对齐及无溢出要求；产品实现未因此改变。

## 实际执行

| 命令 | 结果 |
| --- | --- |
| `node node_modules/@playwright/test/cli.js test quality/cases/preview/markdown-task-lists.spec.ts --workers=1 --reporter=line --output=.test-results/markdown-task-list-final` | 6/6 通过；包含普通聊天、Tasks 审阅、Change 详情、嵌入详情表单的共享 Markdown |
| `node node_modules/@playwright/test/cli.js test quality/cases/preview/markdown-task-lists.spec.ts quality/cases/preview/definition-reference-links.spec.ts --workers=1 --reporter=line --output=.test-results/markdown-task-list-after` | 首轮组合运行；已有外链、失败重试、独立浏览上下文、乱序与中断恢复 4/4 通过；新用例尺寸断言失败及后续校准见上文 |
| `node --test quality/cases/contracts/markdown-rendering.test.ts quality/cases/contracts/test-catalog.test.ts` | 13/13 通过；包含 Current Scenario Catalog 全量绑定校验 |
| `node quality/checks/check-style-contract.mjs` | 通过 |
| `node node_modules/typescript/bin/tsc --project tsconfig.app.json --noEmit` | 通过 |
| `OPENSPEC_TELEMETRY=0 node .runtime/openspec/node_modules/@fission-ai/openspec/bin/openspec.js validate fix-markdown-task-list-markers --strict --no-interactive` | 通过 |
| `OPENSPEC_TELEMETRY=0 node .runtime/openspec/node_modules/@fission-ai/openspec/bin/openspec.js validate --all --strict --no-interactive` | 66/66 通过 |
| `node quality/checks/check-source-size.mjs` | 通过 |
| `git diff --check` | 通过 |

浏览器回归复用生产 Vite 构建出的样式和真实 AssistantThread、DefinitionReview、ChangeOpenSpec、MarkdownView；生产前端构建已随 fixture 执行。Playwright 通配发现会将新增文件纳入现有 preview-browser 定义，未创建额外测试入口白名单。

## 观察与边界

- light/dark、400px/960px 宽、20px/14px UI 字号矩阵通过。检查了浅色宽屏和深色窄屏截图：任务项仅有方框，长正文续行对齐，普通列表和代码保持原语义。
- `.test-results/markdown-task-list-final/` 保存四种布局截图；测试产物不纳入源码提交或正式安装包。
- 来源 `[ ]`/`[x]` 决定方框状态。真实鼠标点击禁用方框不改变原文；来源更新、页签切换、重新加载均确定性投影，Host 调用记录为空。
- Current 未改写、未推广；本差量继续保留为 Proposed。浏览器 fixture 未连接真实 Provider，也未在已安装原生 WebView 中验收；不据此声称 Ready、Human Accept 或已安装版本更新。
