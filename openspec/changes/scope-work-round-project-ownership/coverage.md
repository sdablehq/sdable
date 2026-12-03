| Scenario | Evidence |
| --- | --- |
| 相邻版本移除 WorkRound 冗余项目列 | `work_round_owner_migration_rebuilds_keys_and_preserves_round_facts` 经过 v42 至 v46 产生真实历史布局，检查外来 owner 拒绝、原子回滚、暂存升级、重启重试、既有轮次和 blocker 字节、五表列归属及 worker/reviewer 定位。注册验证拒绝重新加入项目列和同名错误索引。 |

项目布局迁移定向组 16 项通过。WorkRound 写入、会话恢复和 blocker 决议定向组 8 项通过。SQLite 追踪显示 blocker 决议首次 7 条语句，重复命令 4 条语句，两条路径均读取 0 次 Session、Turn 或 Session interaction。此记录覆盖五张 WorkRound 表，不覆盖其他工作对象的数据列迁移。

独立复核复现了 Running 卡片 SQL 已删除项目条件但仍多传一个参数的问题。绑定修复后，v47 的 8 项 SQLite 读量用例全部通过。80 和 800 条历史 Turn 下，当前活动单卡都是 4 条 SQL、95 VM 步，历史角色过滤都是 3 条 SQL、72 VM 步。两条路径均不访问 Session 表。
