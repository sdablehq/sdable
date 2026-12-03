# 限定 Change 删除等待 Agent 的时间

## Why

所属 Agent 会话迟迟没有返回关闭结果时，整个 Change 的删除会一直等待。

## What Changes

Delete 和 Remove 发出正常关闭请求后，对全部所属 Agent Session 共用两秒等待预算。超时后由 SessionController 停用会话，删除计划继续。实际进程关闭仍由原连接 owner 记录；关闭观察未完成不再阻塞此次删除。真实关闭错误和其他本地清理故障仍走原失败与重试路径。Accept、普通 Stop、Project stop 和 App exit 保持自己的关闭合约。
