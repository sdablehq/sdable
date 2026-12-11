## Why
「常用」有独立的选择、持久化与工具入口，并显示“启动时自动连接”。当前连接与启动预热路径没有使用这份名单。

## What Changes
撤除整项偏好及其运行接口，清理初始三项、上限、文案与测试数据。旧配置按原存储兼容机制读取。交付结果涵盖引导、设置和新建或恢复的设置会话。

## Impact
移除 connection-preparation 的「常用列表仅映射已支持的 Agent」及所属场景，修改其中两条关联要求、user-interface/settings 的选择摘要和 agent-collaboration/turn-surface 的 AgentSettings 工具表。默认路由、模型、连接和预热仍各由既有规则决定。