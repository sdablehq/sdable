## 现象与责任

| 触发条件 | 证据 | 责任及处理 |
| --- | --- | --- |
| 原生完成先于 Host Turn 结算 | 复盘记录间隔约 40 秒，单次 Enter 的准确时刻缺失。Host 把两种明确拒绝映射为一个 bool，再持久化为 Suspended | ACP 解码保留原因，Core 原子结算原认领。仅正常发送的 noRunningTurn 退回 Pending，现有 dispatcher 等 Host 释放 Turn |
| 前端渲染或缓存落后于运行时 | 命令参数 steering 决定 Host 是否查看活跃连接 | 删除发送参数。UI 缓存仅预测临时条目的位置，权威回执和队列持续对账 |
| 消费请求尚未确认，原 prompt 结束或断开后回执迟到 | take(old) → end → begin → enqueue(new) → settle(session) 可结算新请求 | Bridge 使用连接内唯一的请求对象。先确认匹配，再发回执。Host commit 必须携带同一边界的身份，旧 prompt 的迟到清理只能结束其持有的作用域 |

## 执行与恢复

复用 ACP 的请求级 idleBehavior 和原生同步 Hook。原包只确认是否消费，Host 只用已有持久队列完成后续派发。启动下一 Turn 前仍走原有准入。队首检查与认领在同一 Session 写 ownership 内执行。取消或未知 Turn 结算继续由既有队列暂停路径处理。旧 Suspended、已发布 Transcript 及已消费 owner 均不转换。无存储结构或序列化语义迁移。

本 Change 使用手工 OpenSpec 和 Git 收束。Human Accept 保持产品既有授权。
