## Scenario coverage

| Requirement / Scenario | 验证 |
| --- | --- |
| 首次挂载只处理可见窗口及其语义依赖 / 重进长会话只处理首屏窗口、阅读位置与渐进补读、图形、表格与图片按需处理、保留窗口缺失或渐进投影失败、冷可见正文等待必要语义依赖；未变化的 Markdown 和图形复用渲染结果 / 未变化内容不重复解析、可见窗口内真实更新 | AssistantMarkdown 浏览器测试、窗口和缓存既有测试；parser 语义对照 |
| 首次挂载只处理可见窗口及其语义依赖 / 追加合并但不饿死正在解析的快照 | 调度单测与真实 Worker 浏览器连续追加测试 |
| 首次挂载只处理可见窗口及其语义依赖 / 替换截短和来源切换隔离在途结果 | 调度单测、浏览器 scope 与替换测试 |
| 首次挂载只处理可见窗口及其语义依赖 / 后台解析失败后重新准备 | Worker 生产边界失败与新任务恢复测试 |

实际执行、失败及修复记录见 [verification.md](verification.md)。新增调度/Worker单测为 markdownLatest.vitest.test.ts、markdownWorkerClient.vitest.test.ts；真实 Worker 及缓存恢复验证为 markdownWorker.browser.vitest.test.tsx、AssistantMarkdownWindow.browser.vitest.test.tsx；构建执行边界为 quality/cases/preview/markdown-worker-build.vitest.test.ts。
