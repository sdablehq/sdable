# Scenario coverage

状态：Proposed；本次 31 项 Repository 测试通过，delta 三元组 9/9 对应。以下绑定使用 delta 的完整 Requirement / Scenario；未修改的 Current 场景保持现有 Catalog 入口。

| Capability | Requirement | Scenario | 验证入口 | 结果 |
| --- | --- | --- | --- | --- |
| authority-persistence | Authority 命令和回执原子提交 | 重复或过期命令 | 既有 Core Catalog；本次定向验证原 Effect Prepare 响应重放 | 原响应重放通过；其余既有场景分支未单独重跑 |
| authority-persistence | Authority 命令和回执原子提交 | 提交失败 | failed_reducer_and_failed_commit_leave_change_attempt_and_receipt_unchanged | 通过；见 verification.md |
| authority-persistence | Authority 命令和回执原子提交 | SQLite 不进入文件回滚 | 既有 Current Catalog 映射 | 本次未执行，映射保持 |
| authority-persistence | Authority 命令和回执原子提交 | Effect 结算保留原命令响应 | restart_preserves_settled_effects_and_prepare_responses | 通过；见 verification.md |
| authority-persistence | Authority 命令和回执原子提交 | Effect 结算写入失败后重试 | failed_effect_settlement_rolls_back_and_recovers_after_retry | 通过；见 verification.md |
| authority-persistence | Authority 导入与恢复分离 | 导入中断或数据冲突 | 既有 Current Catalog 映射 | 本次未执行，映射保持 |
| authority-persistence | Authority 导入与恢复分离 | 完成导入后重启 | scoped_lifecycle_review_postcondition_and_restart_preserve_facts | 恢复路径通过；本次未重跑导入 |
| authority-persistence | Authority 导入与恢复分离 | 当前 Effect 结算后正常重启 | restart_preserves_settled_effects_and_prepare_responses | 通过；见 verification.md |
| authority-persistence | Authority 导入与恢复分离 | 退役 Effect 协议仍被拒绝 | startup_rejects_retired_effect_protocol_without_rewriting_original_receipt；startup_rejects_retired_accept_protocol_without_rewriting_original_progress | 通过；见 verification.md |

证据范围：Core 生产接口与真实 SQLite 事务；不替代原生 App、真实 Agent 或 Human Accept。无持久结构/版本变化，不执行生产数据转换。
