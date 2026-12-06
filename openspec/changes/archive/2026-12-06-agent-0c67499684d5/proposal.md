## Why
进入设置的时机决定探测范围；每个 Agent 的入口与已有配置决定当前页面。来源探测、用户选择和实际连接分别产生结果。
## What Changes
保留 Agent Tab。Tab 下按接入定义显示待支持标签、来源准备区或常驻配置表。四步按运行时、连接组件、认证方式、连接排列，配置表取代上方横向检查和底部重复状态。
## Impact
修改 agent-collaboration/connection-preparation 的首次探测触发和来源缺失语义，对齐 discover-agent-runtime-entrypoints 的显式探测约束。复用已有来源检测、认证编辑、连接切换确认与任务收尾。