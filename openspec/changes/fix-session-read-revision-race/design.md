# 已读位置的责任边界

## 问题归集

| 现象与触发条件 | 证据 | 原因与责任 |
| --- | --- | --- |
| 打开已有会话时报告 `stale session revision: expected 2, actual 4` | `useAgentHistory` 在异步历史读取后把原 Session 快照交给 `onGovernanceRead`；Host 将该版本传给 Core | `mark_read` 把可单调合并的读取位置绑定到整个 Session 的相等版本检查 |
| 同一会话多个读取请求乱序返回时可能相互拒绝 | `mark_read` 推进读取位置时也增加 Session revision | 同一根因；读取位置应取已成立位置和请求位置中更靠后的值 |
| 前端 catch 后仍出现错误提示 | `desktop.invoke` 在抛出异常前调用 `reportError` | 错误由 Core 产生；本次不改统一上报或屏蔽真实错误 |

## 统一修法与复用

最小 owner 是 Core `SessionStore::mark_read`。它已有序号上限校验、单调更新和持久命令回执；Host `mark_agent_session_read` 已经持锁，并在持久化成功后发布新状态。本次只移除读取命令中的整体 revision 相等门禁。其他需要比较整个状态的命令继续保留各自的版本约束。

请求的 `expected_revision` 继续参与原命令指纹，保证相同 command ID 的重试及已有持久回执语义不变，但不再决定读取位置能否推进。它不选择旧 Session 作为写入基础；Core 始终合并当前状态。既有 Schema、版本和回执内容无需迁移。

已比较 [Matrix 的读取标记](https://spec.matrix.org/v1.18/client-server-api/#fully-read-markers)：客户端以房间内的具体事件表达读取位置，由服务端管理状态。这里借鉴位置归属的约束，复用已有 Core 治理序号，不引入 Matrix 协议、联邦机制或新的读取实体。后续未读仍由既有投影计算。

## 文件所有权与验证

本次仅修改 `session/transcript.rs` 的读取命令和邻近测试、前端现有 catch 注释及本 delta。模型选择实现由并行会话处理，本次不改其实现。

先用旧实现运行回归，证明并发版本前进确实被拒绝；再证明旧快照可标记已读、后来内容仍未读、乱序请求不倒退、非法请求不修改状态、SQLite 失败无部分提交、重试和重启保留回执。保持 Current 未推广，coverage 记录 Proposed 场景与真实执行结果。原生 App 和真实 Provider 的验证范围单独说明。
