# Scenario coverage

| 行为 | 受影响的 Scenario | 可执行验证 |
| --- | --- | --- |
| 无有效位置时聊天流保持空白 | 无唯一位置时阅读必要历史材料；旧交互类型或载荷无法完整恢复；没有可验证归属时不补位；无 Agent 顺序锚点时阅读独立治理问答 | `apps/desktop/src/features/chat/UnplacedResult.browser.vitest.test.tsx`；`quality/cases/contracts/definition-history-recovery.browser.vitest.test.tsx` 的未定位治理记录与首屏结算用例 |
| 分页、重试或历史更新恢复位置 | 位置恢复后移除底部副本；有可验证 Part 归属时在原位呈现；归属后来恢复；四类 Human 交互响应关联原请求；问答在重新进入后回到原 Part；更早页面或恢复失败保留治理可读性 | `UnplacedResult.browser.vitest.test.tsx`；`AssistantThread.browser.vitest.test.tsx` 的原 Part 与接续用例；`definition-history-recovery.browser.vitest.test.tsx` 的四类回答分页用例 |
| 状态与操作保持可达 | 历史恢复与当前待处理事项保持可见；blocker 保留阅读区与详情位置；恢复结果替换加载提示 | `ExecutionFeedback.browser.vitest.test.tsx`；`AssistantThread.browser.vitest.test.tsx` 的接续失败重试；`quality/cases/preview/session-recovery-presentation.spec.ts` 的首屏与失败用例 |
| 简单创建无锚点时无卡片 | 创建成功后打开结果；创建 Change 结果关联真实创建调用 | `apps/desktop/src/features/projects/ProjectEntryCreation.browser.vitest.test.tsx` 的原始与重复回放；有锚点的既有验证规则保持原契约 |
| 固定入口仍可读取精确方案材料 | Definition 与确认回到原有业务位置；正文准确承载 Definition 与确认；工具结果截断或包装变化 | `definition-history-recovery.browser.vitest.test.tsx` 的固定入口先读、首屏结算和历史回读用例 |

当前差量沿用既有 Scenario 身份。未修改的 Scenario 继续使用 Current coverage。浏览器测试使用受控 Host/Provider 数据，不代替原生 App 或真实 Agent 回放证据。

直接验收：Chromium 聊天与创建 20 项、方案与分页 9 项、Playwright 会话恢复 9 项、创建历史 1 项均通过。TypeScript、两份 OpenSpec strict 校验及 Current Scenario coverage 命令通过。扩展测试中的 8 项委派正文、1 项方案入口断言在 Git 基线加载下同样失败；部分扩展 Playwright 仍在旧会话导航和历史读取断言处失败。未验证原生 App 或真实 Agent 复读。
