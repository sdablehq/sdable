# Blocker 标题与分隔层级验证

日期：2026-10-17。整合基线：`f306642474133c1a908c54ae61793ce4029ccd7f`（`init`）。本轮在隔离工作树完成外部工程操作，包含前序 `9461ea46221995a49aae84509a55e2cbf4eba87d` 的来源行删除及用户随后授权的标题、分隔调整；不声明由 SDable 自身托管或修改真实交互。

## 原因与改动边界

事项标题使用正文字号，内部“说明 / 决策”却使用更大字号；共享 section 同级边框与 Runtime 条目边框同时出现，Runtime 又以局部覆盖清零共享间距。焦点与边界混淆来自这些展示角色分配。

本轮复用现有 BlockerContent、AgentInteractionView、Disclosure 与字号/间距 token：事项标题使用 heading/semibold 主色；内部标签使用 body/medium 弱色；内部横线移除，section 间距共用 20px。运行页条目分隔线两侧各留 16px；聊天卡片沿用原轮廓，卡片间距 24px。移除 Runtime 重复间距覆盖，不新增容器或全局抽象。标题在窄窗换行，字号仍随外观设置变化。

来源行与失去用途的导航接线一并删除；持久来源、Session 过滤、Reader、处理、接续、草稿、Host/Core/DTO 未改。Composer 跨会话请求仍保留来源文字。整合时 fixture 的相邻行发生冲突：保留 `init` 的 `continuationEvents` 与新增接续消息场景，仅移除 Runtime 的旧来源导航 prop。

## Spec 与覆盖

先修改 `align-evidence-review-contract` 的 `agent-conversation-presentation / Blocker 事项在共享视图中分别可读`，再修改样式。Current 的四个既有 Scenario 均保留，新增来源行与阅读层级 Scenario；原 active 的“进入运行页签查看当前待处理交互”也保留。另同步 `observe-owner-resource-metrics`、`refine-change-history-projection`、`unify-change-workspace` 中携带相同旧分隔规则的“当前阻塞与历史执行记录分区”，保持其他条款。

| Scenario | 证据与范围 |
| --- | --- |
| 查看多个当前阻塞与历史决策 | 13 项回归中的多项独立答案、已处理结果及仅重试接续；Chat/Runtime 多项截图和历史 renderer 页面 |
| Blocker 不重复展示来源元信息 | 共享节点及导航接线残留审查；六组 Chat/Runtime 页面均无来源行；真实来源与未知来源回归 |
| 多个 Blocker 的事项与内部层级清晰 | Chat/Runtime 浅色宽窗、深色窄窗、放大字号六组；HistoryEventContent 浅色宽窗、深色窄窗两组 |
| 查看既有文本记录 | 既有原文 renderer 未改，历史页面保留说明/决定；本轮未单独重跑所有旧纯文本格式 |
| 进入运行页签查看当前阻塞 | Runtime 展示、完整输入宽度、进入闪烁与减少动画回归及主题/长标题页面 |
| 直接处理与业务决定保持精确 | kind-specific response、Definition 精确采纳、未知来源、读取/提交失败与草稿恢复、仅重试接续 |
| 进入运行页签查看当前待处理交互 | 与当前阻塞共用 Runtime 展示回归，专用业务边界保持原样 |

受影响 Current Scenario 保留、active 新增 Scenario 唯一性与上述映射单独核对；映射不是全量 Scenario 执行证明。本轮不推广 Current。

## 执行结果

| 检查 | 实际结果 |
| --- | --- |
| 前端类型 | `node node_modules/typescript/bin/tsc -b apps/desktop/tsconfig.app.json`，退出 0 |
| OpenSpec | 仓库暂存 CLI 1.10.0 对上述四个 active Change 执行 `validate <change> --strict --no-interactive`，全部 PASS |
| 主要浏览器回归 | `node quality/material-inputs/playwright-entry.ts blocker-presentation.spec.ts`，13/13 PASS，25.9 秒；包含本次整合保留的接续消息展示用例 |
| 页面核对 | 临时 fixture 使用生产 renderer 与 CSS；八张截图逐一检查。默认标题 18px/650，内部标签 14px/550；外观基础字号 18px 时分别为 22px/18px；内部 section 边框为 0，多项边界仍在，无横向溢出；Chat/Runtime 无页面异常或来源行 |
| 历史 renderer | HistoryEventContent → BlockerContent 保留两项原始说明、已保存决定和历史适用性；只读、无编辑输入，多项细线及明暗窄窗可读 |
| 补充历史用例 | `execution-content.spec.ts` 的 `completed chat cards keep recorded failures and human follow-up visible` 失败；同一测试在未修改 init 同样失败，见下节，不记为本轮回归通过 |
| 工程检查 | 受影响 Scenario 映射、删除残留、源文件行数与 `git diff --check` 核对；未修改、跳过或放宽已有测试断言 |

主回归截图在 `.test-results/playwright/artifacts/`；独立页面截图及布局数据在 `.test-results/blocker-hierarchy/`。补充失败的 `results.json` 与 trace 保留，`results.json` 为后运行的补充测试结果，不代表主回归 13 项；主回归结果以上述实际命令输出为准。临时脚本及入口均位于忽略的 `.test-results/` 目录。首次历史临时入口位于仓库根输出目录时无法解析 quality 所属 React，移动至 quality 的忽略目录后执行成功；产品或测试配置未改。

## 已有失败与验证边界

补充测试在 `quality/cases/preview/execution-content.spec.ts:43` 等待 `completed-human-blocker .execution-content` 超时；本轮与未修改 `init` 的结果相同。fixture 的 `completedWithHumanBlocker` 仅复制普通 completed execution 并更换 ID，没有提供所期待的 Human blocker 内容；该 ActionExecutionCard 路径当前也不消费 BlockerContent。调查止于基线归类，不修改 fixture、断言或产品代码。修改分支 trace 位于 `.test-results/blocker-history/artifacts/`，`init` 基线位于其 `.test-results/blocker-history-baseline/artifacts/`。

本轮未执行完整 Core/Host Catalog、完整前端构建、安装后原生 App 或真实 Provider/Agent。页面和浏览器结果不代替真实 Agent/原生证明、Ready、Human Accept、Current 推广或发布。工程 commit 与 fast-forward 合并结果以 Git 历史为准。
