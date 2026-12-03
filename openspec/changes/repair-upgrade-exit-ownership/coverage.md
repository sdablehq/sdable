# Scenario coverage

| Scenario | 证据 | 边界 |
| --- | --- | --- |
| 支持的旧 Project 需要 Git 清理才能升级 | Core v30 + BackedUp fixture、Host Prepared fence fixture 各 1 passed；真实 v30→31 升级及二次业务回读通过 | 真实来源无 Prepared receipt，两项 fixture 不证明同一 Host 组合。 |
| 历史来源或恢复事实无法确定 | 上述 Core/Host 定向测试覆盖错误版本、维护屏障和 Prepared reservation | 未知来源与 Prepared 组合限于分层 fixture。 |
| 关闭观察到期后等待决定 | Host Coordinator 19 passed；源码确认自动 watcher 和专属 Preview 重扫入口删除；真实空闲已连接及活动 Agent 两次 CmdQ 后进程退出 | 未真实触发 35 秒超时、Human retry 或 force；显式 retry 可能重复请求在途 owner。 |
| 历史 Session 与未派发工作并存 | Core 候选集合及 Host 历史 sibling、并发 child 接纳测试通过；真实活动 Agent 退出前后原 445 Session 字段未变 | 真实 child Agent 委派未验证。 |
| 启动前失败的子任务被关闭并再次读取 | Core 连接关闭保留失败、Host follow-up/迟到派发与重复 exact stop 定向测试通过；真实启动收束的 4 child 失败在后续两次退出及重启保留 | 未进行真实 child Agent 委派。 |
| 历史子任务的失败已不可证明 | Host `project_stop_settles_durable_children_before_closing_session_owner` 通过；真实重启按当前事实收束 4 个无 Turn child | 不伪造历史失败。 |
| 带 Definition plan 的 Session 需要重启收束 | Core restart fixture 与 stale guard 各 1 passed；真实 Project 两次正常打开、10 张 Definition 表逐行保留 | 真实数据无非空 reservation。 |

Current coverage 命令只生成映射，不执行测试。详细命令、失败历史及原生边界见 verification.md。
