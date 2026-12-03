# 修复升级与退出的所有权闭环

## Why

受支持的旧 Project 在准备前参与全局 Git 恢复发现，但发现只接受当前数据库，导致升级清理所需的 Git 写入被自身的未完成发现阻断。退出观察超时后自动重新执行关闭；历史 Session 被重复处理，子任务启动失败还会被连接关闭清除，产生不必要的写入和错误活动状态。

## What Changes

- 在准备前用明确登记的历史来源验证和恢复投影发现 Git 排他事实；未知来源与未决写入仍保留拒绝。
- 退出观察到期后提供 Human 决定，不因空闲快照重发停止；原轮完整成功回执可自动完成退出；显式重试沿用原入口，其在途 owner 重复请求边界不在本次解决。
- 项目停止处理真实资源 owner 与持久未完成工作，保留已接纳但尚未派发、队列和恢复事实；历史展示本身不产生关闭工作。
- 连接关闭不得抹除子任务启动失败的业务事实；重复停止保持幂等。
- Session 启动恢复复用完整快照读取，保留 Definition plan、关联和预留的原并发校验。

## Impact

关联 application-exit、storage-compatibility、Session 与 Git 恢复；与 unify-managed-process-execution、supervise-host-task-failures、unify-database-storage-evolution 和 settle-agent-discovery-on-exit 共同适用。本变更采用外部工具与手工治理，不代表 Core Ready、Human Accept、Current 推广或发布。
