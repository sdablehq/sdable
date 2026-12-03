# Core 与存储整合记录

状态：Core 实现、定向及完整 Core 验证完成；本记录不推广 Current。完整 Catalog 的 Host 既有失败及其他边界见 [integration.md](integration.md)。

## 不变量和有限边界

- Ready 实际 requester、Review 的 readyRequestId、一请求一 reviewer 与原子 Session / Review 接纳沿用 init。重试不重置 outcome，不重新覆盖首个 Preview 快照；相同语义输入仅忽略 admission 派生状态和 Preview 环境差异。
- 正式 Requirement 结果、完整键集合、幂等 / 冲突 / 失效、结构化诊断沿用本 Change。按 Session 读取完成态复用唯一的 review_is_applicable 判定；不以同输入的别次 Review 代替当前来源关联。
- 原步骤 `project-unified-v3-to-review-request-source-v4` 保留；新增 `project-unified-v4-to-review-context-v5`。新建直接 layout 5。逐段原子转换及恢复使用现有 Project staging、事务、发布和回执，不修改旧摘要。
- 文件责任限于 Core EvidenceReview / Ready 历史格式、Authority 接纳的邻近测试、ProjectDatabase 版本入口、storage_compatibility 的规划 / 执行 / 恢复 / manifest 和邻近迁移测试、显式 ProjectImport 与历史生产者 fixture。Host / UI / 共享规则 / 主 delta 与 coverage 由各自 owner 维护。

## 来源与转换

| 精确生产者 | 输入和转换 | 保留证据 |
| --- | --- | --- |
| `61456e8a7` Review 与退休的 App Data 文件写入器 | 无 readyRequestId / Preview / diagnostic；3→4 工作表增加未知来源，显式导入复用同一历史转换 | 原输入、policy、逐 binding 结论、失败文字；原文件字节与 fingerprint |
| init `5b56de3d3` 的 layout 4 | 当前 work Review 与新历史含 readyRequestId；其 3→4 只改工作表，因此更早历史仍是完整 v3 Review | 已知 requester / Ready 关联保持；v3 历史关联明确 null；不从 action owner、Session 顺序或当前环境猜测 |

固定 v4 Review / Ready 编码器归属各自模型的 storage 子模块；原 3→4 不依赖当前 DTO。4→5 校验完整来源后转换 work_reviews、change_history_events 和 change_history_imports，同一事务提交版本。另一未发布 feature 的同号 v4 不是登记来源，拒绝并保留原件。

来源格式见 [v3 fixture provenance](../../../crates/sdable-core/src/storage_compatibility/fixtures/review-layout-v3.source.md) 和 [v4 fixture provenance](../../../crates/sdable-core/src/storage_compatibility/fixtures/review-layout-v4.source.md)。这些是精确 writer 形状的合成 fixture，不是生产用户数据、原生 App 或真实 Provider 证据。

## 验证计划与结果

本轮已实际执行 Core 定向测试，均通过：`evidence::review::` 13 项、`storage_compatibility::` 80 项、`project_import::` 13 项、`authority::repository::evidence_review::` 3 项。使用 `cargo test -p sdable-core <filter> --lib -- --nocapture`，并设置 `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0`；日志保存在忽略目录 `.test-results/review-result-integration/core-review.log` 与 `core-storage-import.log`。覆盖以下边界：

- EvidenceReview 完整结果、重试与冲突、Preview 独立性、SQL 回滚；Ready requester 与原子接纳来源 / 停止 / 重启。
- 既有 3→4 真实目标与 4→5 两历史生产者、已知 / 未知来源、二次业务回读。
- 后置历史载荷失败时回滚先前已转换行和版本；提交前故障重试；不支持的同号 v4 拒绝且原件不变。
- 旧 App Data 非空导入、全量分区 / 发布 / 回读，使用退休 writer 的字段形状。
- 原历史步骤及整链注册、恢复 / 再打开；未改写既有步骤 ID、审计摘要或来源版本。

轻量导航与正式摘要已接入同一 Core 结果规则和 Host 活跃 Turn 投影。SQL 回读测试的 6 类状态、Host 1→5 升级链 13 项和登记 5 项定向执行通过；正式 Catalog、真实 Agent 与原生范围由 [整合验证记录](integration.md) 汇总。
