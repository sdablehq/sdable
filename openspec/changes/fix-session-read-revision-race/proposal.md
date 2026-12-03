# 修复打开会话时的已读版本冲突

## Why

Human 打开已有会话后，历史读取持有的 Session 快照可能落后于 Provider 连接、模型选择或另一次已读提交。Core 当前用整个 Session 的 revision 相等条件拒绝 `mark_read`，使本可安全合并的读取位置更新报错。前端捕获异常发生在统一错误上报之后，不能消除原因。

## What Changes

- 已读命令在 Core 最新 Session 上只向前合并 Human 实际读取的治理序号，不因整体 revision 前进而拒绝。
- 保留读取范围校验、Session 身份校验、命令指纹及原回执重放；不把后来新增的内容一起标为已读。
- 复用 Host 写锁、克隆后提交和现有 SQLite 原子事务；存储结构、命令参数与回执格式保持不变。

## Capabilities

### New Capabilities

无。

### Modified Capabilities

- `agent-conversation`：明确读取位置在并发 Session 更新下的合并、拒绝及恢复行为。

## Impact

修改 Core 的 `SessionStore::mark_read` 与邻近测试；前端仅更新过时的错误处理注释。现有 `delegate-conversation-history-to-agents` 的治理读取序号边界、`fix-project-session-read-scope` 的 Project 读取边界和 `unify-discussion-session-selection` 的选择语义继续有效。

这是用户授权的外部工程修复。仓库 delta 和 commit 不创建 SDable Draft，不确认 Definition，不构成 Run、Ready、Human Accept 或发布。
