# Scenario coverage

本表对应本 Change 的 Proposed delta，Current Catalog 保持原状。

| Scenario | 可执行验证 |
| --- | --- |
| 跨入口显示任务状态 | `quality/cases/preview/markdown-task-lists.spec.ts` — task markers：普通 AssistantThread、DefinitionReview、ChangeOpenSpec 与嵌入详情的 MarkdownView |
| 混合列表和嵌套结构 | 同文件 — mixed and nested lists：普通圆点、编号、任务层级与代码围栏 |
| 长任务和块级内容换行 | 同文件 — task markers：明暗主题、400/960 宽、14/20 字号、首行与续行几何、多段内容 |
| 阅读和重新投影保持只读语义 | 同文件 — task state follows source：点击禁用、页签切换、来源更新、重新加载与 Host 调用记录 |
| Tasks 方框与正文起点对齐 | 同文件 — task markers：对照所在 Markdown 容器测量顶层方框位置，并保留嵌套/混合列表与正文换行验证；执行结果归入阅读表面归档覆盖 |

已有边界回归：`markdown-rendering.test.ts`、`definition-reference-links.spec.ts`；Current Scenario coverage 使用 `test-catalog.test.ts`。运行结果见验证记录，不以登记或测试发现代替实际执行。

此前执行结果：原有四条 Proposed Scenario 均由最终 6/6 浏览器用例覆盖；Current Catalog 及 Markdown 合约 13/13 通过。具体命令、修复前失败和证据限制见 [verification.md](verification.md)。本次新增对齐 Scenario 的结果见阅读表面归档覆盖。
