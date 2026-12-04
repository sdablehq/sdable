## Why
用户需要在首发前选好档位。当前 Cursor 在初始化时开独立会话读取目录，档位选择因此提前占用连接。一次退出现场有 Cursor 进程停在资源核验阶段，其创建用途尚未证实。

## What Changes
模型菜单按需读取列表，选定模型才读取档位。Composer 草稿持有原生会话直至首发或放弃；Settings 完成读取即释放。App 退出沿用 Host 的资源回收流程。

## Capabilities
### Modified Capabilities
- application-platform/startup
- agent-collaboration/connection-preparation
- agent-collaboration/provider-protocol

## Impact
涉及 Cursor Provider、Host 准备与回收、Composer 模型菜单和 Settings 意图设置。