# 按职责缩减 Agent 首轮输入

## Why

普通 Turn 重复接收全局流程，并在派发前加载可能不会读取的精确材料。首条消息入队与 Git 写入准入也发生在不同责任边界。

## What Changes

- 按当前职责提供提示，普通输入只携带当前目标、适用 Principles 原文、精简上下文与材料发现入口。
- 普通 Turn 延迟精确材料读取及版本计算，继续使用现有 scoped MCP。返工交接和独立 Reviewer 保持精确材料语义。
- 普通首条消息持久接纳不预先解析 Git。可执行 Turn 继续使用实际 Workspace 和原生权限。
- 当前选型目录 Ready 后，首条消息原子接纳。Turn 复用定向事实，展示补读和可选材料不阻塞实际派发。

- 由 Agent、Change、Session 与投影的现有 owner 准备并发布各自事实，缩短实际派发路径。详见 design.md。
