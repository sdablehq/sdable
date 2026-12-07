## Why
每次激活默认暂停，新自动操作须显式 Play。跨次打开需要恢复的是授权、容量、任务和原操作关联。上次的 paused 值不参与这次决策，缺少独立的持久化用途。

pauseReason 将手动暂停、关闭、重启和故障编码成一个字符串。这些事实分别由当前开关、项目生命周期、新实例的初始状态和结构化错误表达。现有恢复流程没有按该字符串选择的独立动作。

重复表达会产生两个判断来源。界面同时读取结构化故障和 pauseReason == "failure" 来决定按钮状态。关闭路径则在生命周期进入 Closing 后再申请普通写句柄记录 projectClosed，空闲项目也会因此报错。

## What Changes
将托管开关归入当前 Project 激活实例。从持久配置删除 paused、pauseReason，从当前托管接口删除暂停原因。保留队列观察、授权和已受理操作的结算。

## Capabilities
修改 change-lifecycle/orchestration。Project 库沿用 persistence/versioned-stores 和 persistence/maintenance-publication。项目移除按 project-lifecycle/closeout 验收。

## Impact
涉及 Core 托管仓储、Project 库升级、Host 调度与关闭、桌面托管视图及原生测试探针。