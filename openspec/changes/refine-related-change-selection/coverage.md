# Scenario coverage

Current is not promoted. Existing preview-browser and Core Catalog owners remain the executable discovery paths. Proposed scenarios are mapped below; a binding alone is not proof of execution.

| Proposed Scenario | Executable evidence |
| --- | --- |
| 查看未选择的关联 Change | related-change-selection.spec.ts: bilingual names and empty projection; Definition/Create source integration |
| 编辑超过五个候选 | related-change-selection.spec.ts: production scroll region with >50 eligible records and mixed stages |
| 选择达到上限后重新选择 | related-change-selection.spec.ts: five selected, sixth disabled, deselect/reselect and cancel |
| 跨页浏览并恢复读取 | related-change-selection.spec.ts: cross-page selection, query failure and retry |
| 取消记录占据近期历史 | range_query/tests.rs: excluded-stage traversal before limit; related-change-selection.spec.ts IPC fixture |
| 排除条件与游标范围一致 | range_query/tests.rs: exclusion scope and numbered-query rejection; changeQueryRequests.test.ts: concurrent query isolation |
| 候选取消后刷新 | range_query/tests.rs: expired cursor and refreshed exclusion |

Inherited Current scenarios remain in force: change-definition / Change Description 使用一致的编辑与只读投影 / 删除记录不出现在上下文候选; change-board-query / 看板按阶段查询有界有序的摘要页、看板按列显式追加下一页、未打开的卡片按需读取摘要且不水合详情; 查询失败后重试. Browser IPC simulation does not establish native Host or real-Agent execution.

## Executed evidence

- Focused Core range-query suite: 8 passed, 1 existing ignored production-size measurement.
- Focused browser suite: 5 passed with production selector, names, Definition layout and creation components, simulated Host IPC and the relevant production stylesheets.
- Query request tests: 3 passed across the adjacent request test and existing board-time-query tests. The new adjacent test is registered in the existing change-lifecycle Catalog definition.
- Strict delta validation, Current coverage inspection, Catalog diagnostics and source-size check passed.
- After the explicitly authorized type-dependency repair, strict typechecking (13 projects, 742 maintained sources), production build and artifact isolation pass. Catalog frontend-build still fails its final chunk-size gate (510.44 kB against 500 kB). The browser suite was rerun with the updated dependency graph: 5 passed. See [verification](verification.md).

The browser fixture supplies the parent edit/save/cancel state; it does not execute ProjectEntry or persist changes in Core. Actual ProjectEntry prose removal and use of the existing selectors were reviewed in the task-only source diff. Core query tests separately execute the real Authority repository. Neither layer proves native App or real-Agent behavior.
