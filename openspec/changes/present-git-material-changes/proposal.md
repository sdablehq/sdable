# 在操作发生的位置展示 Git 材料变化

## Why

现有 Git owner 已区分材料变化和真正的故障。

## What Changes

桌面应保留该事实，在触发的按钮、对话框、读取内容或已有 Progress 中显示结果。用户使用原有入口决定后续动作。已处于 Play 的 WorkRound 遇到 Ready 目标前进时保留原状态，提示检查；Human 决定是否返工。

适用于已观测的引用和工作区材料变化，以及依赖该材料的操作。与现有 Accept 确认、Action 回执以及 MCP 结果配合。Change Delete、Remove、清理和 Project 换绑的资源规约另行处理。

设计参考 [RFC 9110 §13.1.1](https://www.rfc-editor.org/rfc/rfc9110.html#section-13.1.1) 的条件写入。它将旧依据失效与操作已经成功区分。桌面复用原命令和回执合约承载这两个事实。
