# Project 布局升级验证

## 来源与正常打开

| 生产来源 | v1 的 Initiative 布局 | 升级验证 |
| --- | --- | --- |
| `e2a67b02a` | 尚无 Initiative 表 | 从此提交的正式建库入口导出空业务库的 DDL 与配置样例。正常准备创建全部 Initiative 表与索引。 |
| `fbbb3ebbc` | 5 张表、3 个显式索引 | 复用已发布 DDL 还原来源。保留既有草稿，补充剩余的确认与成员结构。 |
| `c1c12017f` | 14 张表、7 个显式索引 | 回读来源，保留既有记录，在同一事务提交目标版本。 |

`cargo test --locked -p sdable-core --lib -- project_storage:: storage_compatibility::manifest an_incomplete_current_database` 执行 44 项并通过。覆盖三个 v1 来源、变形与残缺来源的拒绝、约束失败后的结构与版本回滚、重试与二次打开。

原生 Host 定向执行 `project_data::upgrade`、`startup_preparation::recovery::tests` 和 `storage_upgrade::tests`，含显式启用的现场副本验证，共 9 项通过。使用只读连接复制真实的无 Initiative 项目，正常观察、打开，再按表比较全部原始行数和双向差集，重开后通过 Session 和 Authority 业务读取器。覆盖写租约冲突、升级前备份和已提交步骤的重启恢复。首次测试把同一备份的 WAL、SHM 辅助文件计作多份备份；按 SQLite 主文件识别备份后重跑通过。

真实 Codex ACP 在从无 Initiative 的合成 v1 数据库自动升级后完成交互，验证增量事件、工具调用和持久化 Turn 的历史回读。现场副本只在本地用于数据比对。未打开已安装图形界面或发布安装包。

## 合并检查与发布清单

布局门禁回放两次历史同版本变更，分别报告 8 个和 13 个对象差异并拒绝。以原发布版本为基线比较本次建库结果，报告版本 1→2、21 个对象差异并通过。布局比较、存储清单及打包测试共 12 项通过；桌面 TypeScript 类型检查通过。原生可执行文件导出的 13 种格式通过发布锁比对。

本次 delta 及两份受影响 Current Spec 通过严格校验。Scenario coverage 将前序项目升级后重开关联到 Core，将同版本布局变化关联到 Vitest。全库 Current Spec 严格校验为 100 项通过、7 项失败，失败项在未改动的 Change Definition、Initiative 和 Git Runtime 规范。

全库文件大小检查另报告 7 个已存在的超限文件，其中 4 个位于其他 release 工作树；本次修改的行为文件均在限制内。
