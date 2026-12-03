| Scenario | Evidence |
| --- | --- |
| 相邻版本移除剩余工作记录项目列 | `work_owner_migration_preserves_gate_sequence_audit_and_command_observation` 从 v47 转换真实 SQLite，覆盖错误 owner、未知有值列、事务回滚、暂存转换、重启重试及不重复转换。保留长操作、门禁结果和 Ready 审计原始 JSON。目标库拒绝同名错误索引及错误 JSON 路径。 |
| 工作记录查询使用已打开项目库的归属 | 同一测试通过实际 Authority 仓库读取已迁移长操作，错误项目归属请求被拒绝。Work 与项目导入用例验证证据、候选、Review、图像引用和恢复事实。 |
| 以源命令定位长操作进度 | `command_lookup_uses_one_indexed_read_and_preserves_ordered_matches` 确认实际查询计划使用 `work_actions_source_command`，保留按 ID 排序的两条匹配。无关 Action 从 80 增至 800 时，均为 1 条 SQL、28 个 SQLite VM steps。 |
| 迁移后继续分配门禁序号 | 同一迁移测试保留原序号 7 与下一序号 11。强制门禁写入失败后仍为下一序号 11，重试使用 11 并原子推进到 12。 |

相邻迁移定向组 17 项、Work 数据组 29 项、项目导入材料组 3 项、材料引用组 3 项和发布清单用例均通过。Core 仓库定向组 114 项通过、1 项忽略。另有 3 项失败在独立编译的 `f30b3d43a` 基线上逐项复现，分别涉及停止后实现准入、跨项目资源匹配和时间范围测试。它们仍记录为失败。测试使用隔离的 SQLite 夹具，未执行用户项目的真实数据升级或桌面耗时测量。
