## Why

独立调用者能用 worktree-git 分配和回收工作树，但读取对象、历史和执行 Git 仍要复制桌面 Host 私有实现。现有接口也无法独立表达分层改动、原生恢复和远端效果。

## What Changes

扩展已登记的通用 Rust 包 worktree-git。调用者提供仓库、执行环境和授权，取得结构化事实，业务仍决定现场归属、集成资格和回执结算。迁移 Host 共用的命令构造与读取逻辑。保持既有材料、回执、进程监管、受管工具和历史初始化标志兼容。

## Capabilities

### New Capabilities

- generic-git 提供仓库操作、版本与工作内容、协作和恢复。

## Impact

限于 worktree-git、Host Git 适配及必要构建接线。无新增面向用户或 Agent 的命令入口。
