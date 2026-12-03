# Scenario coverage

| Scenario | 执行证据 |
| --- | --- |
| 升级已有的单方案 Session | 干净 checkout 的 `complete_project_versions_and_legacy_drafts_survive_atomic_conversion_and_reopen` 检查原方案、完整绑定及版本回读。 |
| 转换中断与响应丢失 | `historical_version_without_preparation_binding_migrates_and_reopens` 和真实快照副本均在提交前注入失败，确认版本仍为 53 且无新表。重开后提交 54，重复进入时以已提交版本验证，未再执行转换。 |
| 方案归属明确但历史准备绑定未知 | 相邻单测验证原 plan ID、fingerprint、材料及未知绑定。真实失败快照副本的 40 个版本均保留原归属且不获得首次确认资格，18 条原保存命令通过当前 Core 业务 owner 原身份重放。 |
| 无法精确归属的旧记录 | `unprovable_owner_or_conflicting_preparation_binding_preserves_v53` 分别验证缺少所属方案、材料与既有绑定冲突时的拒绝和原子性。干净 checkout 的 `inconsistent_origins_and_save_relations_are_rejected` 验证原保存命令关联的拒绝路径。 |
| 新项目与升级路径到达同一格式 | 干净 checkout 的 `historical_single_plans_preserve_exact_facts_through_rollback_restart_and_replay` 验证旧读取器拒绝 54 及完整链后的业务回读。真实快照副本经 55、56 后由当前方案和 Session 读取器回读。新项目初始化的合约沿用 Current，此次没有单独重跑该入口。 |
| 已登记历史步骤保持唯一连续 | 两条相邻单测都由已登记转换从 v2 构造真实 v53 布局，随后执行唯一的 53→54。步骤登记及顺序没有改动。 |

干净 checkout 中运行 `cargo test --locked -p sdable-core storage_compatibility::project_layout_v54 --lib`，8 条通过。用临时测试从事故 v53 快照复制数据库并仅在临时目录运行 Rust 的 53→54 转换及版本回读。v54 的方案、提案、材料、绑定、校验、保存命令、Session 和 Authority 回执及锚点记录与 v53 逐行一致。验证边界为 Core 数据升级和业务回读，未启动桌面 App 或真实 Agent。
