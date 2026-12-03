| Scenario | Evidence |
| --- | --- |
| 相邻版本移除 Session 冗余项目列 | `session_owner_migration_preserves_records_and_resumes_after_rollback` 从已有 v45 Session、Turn、锚点和 blocker 来源执行 v46，验证异项目行拒绝、提交前失败回滚、暂存转换、重试和二次打开。验证者拒绝重新加入的项目列与同名错误索引。 |
| 读取项目会话使用已验证的归属 | 同一测试打开迁移后的项目，通过生产 Session family 和 Rail 标题读验证项目归属。错误项目请求在内存拒绝。 |

真实 SQLite 追踪记录了 v45 家族读中的 25 条重复布局和行归属校验语句。现行家族读执行 28 条语句，包含事务开闭和业务数据读取，布局及行归属探测为 0 条。旧 Definition 表存在探测另外移除了 2 条。Rail 标题页仍为 1 条 SQL。错误 owner 请求执行 0 条 SQL。夹具追踪未测桌面页面的耗时。
