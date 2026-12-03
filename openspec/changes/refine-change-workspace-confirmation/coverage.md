# Requirements 入口展示 coverage

| Requirement / Scenario | 验证 |
| --- | --- |
| Draft 可视结果通过原地编辑器新增 / 在 Draft 详情新增可视结果 | `quality/cases/contracts/draft-visual-result.browser.vitest.test.tsx` 的「快速新增只有写入成功才清稿，取消零写入，失败留稿并显式重试」覆盖 Draft 入口打开后的空输入、取消、保存和失败重试。入口位置、对齐和边框仍依原生布局观察核对。 |

| Specs 文档展开与收起 / Human 展开 Specs 文档 | `tests/preview/change-description-openspec.spec.ts` 验证初始收起、鼠标展开、键盘收起与再次展开、完整 REMOVED 正文、无派生 Requirement 时保留文档、操作无 IPC 写入；缺失文档空态继续遵循 `separate-description-openspec`。使用浏览器 IPC fixture，不代表原生桌面或 Human Accept。 |

本次展开功能合入验证：隔离提交副本 TypeScript、生产构建、3 项浏览器用例通过；OpenSpec strict、Current Scenario coverage catalog 与行数检查通过。详情契约测试中的展示断言通过，既有 typography 字体断言仍失败，未修改或放宽。

## 统一工作区后的覆盖归属

旧一级执行及其预览／日志／验收导航的 Scenario 已由 [共享工作空间 Current](../../specs/change-workspace-presentation/spec.md) 替代；历史验证记录保留，不用于证明新导航。其余原始内容、能力和权威边界继续保留。

| 旧方案保留阅读且不作为当前执行输入 | Core definition_freshness three-input edit/restart/regeneration test; SQLite outdated_definition_documents_survive_sql_commit_and_reopen; Host compile and execution preparation filters invalidated documents; browser branch edit retains old Proposal and shows outdated reminder. Live Agent execution not claimed. |

## 2026-09-25 共享表面验证

Detail 主卡、灰色附属状态条、完整 Requirement、当前阻塞和历史卡片已接入共享表面。Detail/Execution 的受影响浏览器场景与定向展示合约通过，新增检查覆盖生产 CSS 顺序、多条 Requirement 的完整轮廓、深色悬停、内部平面、灰色状态条叠接和窄窗。三个 active delta 的 OpenSpec strict、Current Scenario coverage、前端类型检查、Vite 构建及样式/行数检查通过。完整命令边界与扩围中的既有/并发失败见 [全局视觉验证记录](../unify-application-visual-system/coverage.md)。结果为源码和浏览器 fixture，不等同原生 Tauri、真实 Agent 或 Human Accept。

## 2026-09-26 明暗表面方案映射

本次仅将 Detail 主卡、完整 Requirement 与 blocker 的表面要求指向 application-visual-system 的主题 card 规则：light 浅投影，dark 无装饰阴影。相关场景映射到 [统一视觉方案 coverage](../unify-application-visual-system/coverage.md) 的“Human 阅读主表面与独立内容单元”“Human 查看附属上下文与临时浮层”“Human 在深色中区分相邻表面”。

这些是待实现 / 待执行的扩展，不改写前述历史结果，也不宣称已完成新的深色验收。

## 阅读编号边界同步（2026-10-15）

随阅读条款推广，本 Change 的“Change Detail 使用统一内容边界”只同步两处编号范围：两位编号用于平铺列表，R Tabs 遵循其专属约定。其他布局差量和待验任务继续 active，本次没有整体推广本 Change。
