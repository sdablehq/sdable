# Scope domain projections and subscriptions

## Why

Board 的单页请求仍可能预热至多 512 条摘要或重建项目快照；Surface 把 Board、Session Rail 和其他读取放在同一首屏门槛。普通 Change 更新也可能唤醒 Coordinator 遍历项目。返回页大小无法限制这些隐藏读取。

## What Changes

- 定义数据 owner、投影及通知范围。Host 复用进程内类型化通知和受管任务，桌面同步复用 Tauri Events 与现有项目 SQLite。
- 批次一：项目准备和 Surface 各消费面的读取分开；Board、Session Rail 分别按当前窗口有界读取，去掉交互读中的项目快照重建和发布比较预热。
- 普通 Change 摘要的定向发布、Board 单卡更新及缺口恢复可独立验收；已存在的 Coordinator 观察也只按已知身份查找。
- [WorkRound blocker Change](../workround-blocker-coordinator-73cbc5969214/proposal.md) 单独负责决议写入、既有未决数据迁移和推进恢复。只有从 blocker 决议开始的端到端链路依赖该 Change。
- 每批以物理读取和实际组装范围验收；项目 Stop、导出、升级等显式操作仍遵循自身 owner 和范围，不通过投影推断目标。

## Capabilities

### Modified Capabilities

- `entity-read-projection`: 发布边界、订阅与恢复，首屏有界投影。
- `change-board-query`: 独立可见窗口、串行游标、按身份更新及缺口恢复。

## Impact

项目打开行为修改既有 [fix-project-opening-navigation](../fix-project-opening-navigation/proposal.md) 的 active delta，并与 [fix-project-session-read-scope](../fix-project-session-read-scope/specs/entity-read-projection/spec.md) 对齐。现有 Session 增量、执行进度和 Ready 交付 Change 保留各自责任。Current 保持不变；文件改动和 Git commit 不代表 Human Definition 确认或 Accept。
