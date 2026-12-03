# Blocker 来源行移除验证

日期：2026-10-17。基线：`f16e4c3bee7afc00e6c30ee438d63054058fc5e3`。本轮在隔离工作树实施，属于外部工程操作；不声明由 SDable 自身托管执行，不修改任何真实业务交互。

本文件保留前序来源行删除的独立验证范围；后续标题与分隔调整及同 `init` 的组合验证见 [标题与分隔层级验证](verification-blocker-hierarchy.md)。

## 范围与责任

用户要求删除 blocker 中的整行来源信息。先修改本 Change 的 `agent-conversation-presentation` delta，再删除 `AgentInteractionView` 的共享来源节点及仅服务于来源导航的回调接线；删除该节点的不可达样式，适配已有 Runtime fixture。

运行页、聊天阅读区及同一卡片的处理后/接续失败状态不再展示来源标签、会话标题、会话 ID 或“查看来源”。持久来源、Session 过滤、交互处理、接续和草稿逻辑未改。Composer 跨会话待回答请求的来源文字保留。标题字号与分隔线的设计建议不属于本轮删除范围，未实施。

Current 的完整四个既有 Scenario 保留在 active delta；新增“Blocker 不重复展示来源元信息”并关联本文件与既有浏览器回归。未推广 Current。

## 执行与结果

| 检查 | 实际执行与结果 |
| --- | --- |
| OpenSpec | 仓库已暂存 OpenSpec CLI `1.10.0` 执行 `validate align-evidence-review-contract --strict --no-interactive`，PASS；PATH 中 `1.7.0` 的初次通过不替代该结果 |
| Scenario coverage | 核对本 Requirement 的四个 Current Scenario 全部保留，新场景唯一且存在 coverage 行，真实来源/未知来源接续边界均保留，PASS；只表示受影响范围映射，不宣称全库覆盖 |
| 前端类型 | `node node_modules/typescript/bin/tsc -b apps/desktop/tsconfig.app.json`，退出 0 |
| 浏览器回归 | `node quality/material-inputs/playwright-entry.ts blocker-presentation.spec.ts`，12/12 PASS，25.4 秒；使用原有浏览器材料准备入口 |
| 页面观察 | 检查本次回归生成的中文展开 Chat、Runtime 浅色、Runtime 深色窄窗口截图：来源行及导航均消失，原事项、说明、决策与操作仍可见 |
| 删除残留 | 前端 `onOpenSourceSession`、`onOpenInteractionSourceSession` 和“查看来源”/`View source` 无残留；`agent-interaction-source` 仅保留 Composer 来源标识及其样式 |
| 工程边界 | `git diff --check` PASS；被修改行为文件最大 680 行；无 Core、Host、DTO、持久数据、交互提交实现变化 |

浏览器回归覆盖 Chat/Runtime 位置和输入宽度、多项独立答案、modal 转 blocker 草稿、处理后仅重试接续、未知来源不可接续、精确 Definition 决定、原生许可独立路径、读取失败以及提交失败后的草稿保留/恢复。既有断言未修改、未跳过，也未为样式删除新增低价值测试。

初次 `pnpm --filter @sdable/quality test:playwright blocker-presentation.spec.ts` 在启动器尝试自动重装复用依赖时以 `ERR_PNPM_ABORTED_REMOVE_MODULES_DIR_NO_TTY` 退出，未执行测试。随后直接执行该 package script 指向的同一 Node 入口并通过；没有允许清空共享依赖，也没有改变仓库测试或 pnpm 配置。

浏览器结果保存在工作树 `.test-results/playwright/results.json`，截图保存在 `.test-results/playwright/artifacts/`，均为本轮 fixture 产物，不作为正式产品材料。工作树复用了现有依赖；本轮生成的未跟踪 `tsconfig.app.tsbuildinfo` 已清理。

## 验证边界

本轮未执行完整 Core/Host Catalog、完整前端构建、安装后原生 App 或真实 Provider/Agent 路径。结果仅证明来源行删除、前端类型和既有浏览器交互回归，不代表真实 Agent/原生证明、Ready、Human Accept、合并或发布。
