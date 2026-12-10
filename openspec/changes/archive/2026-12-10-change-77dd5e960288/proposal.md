## Why
同一次 Turn 失败经 Host 原始诊断与 implementChange 回执到达前端。回执观察器根据 failed 再次调用通知入口，造成第二条全局通知。

## What Changes
执行回执向项目页面、步骤和历史交付执行结果。观察器收到失败回执时只更新执行状态。由应用统一通知入口消费来源确认的当前故障，同一次故障只弹一次。

## Impact
修改 user-interface/diagnostic-reading 的既有通知 Requirement。诊断归属、回执落库和工作轮次接续沿用既有合约。