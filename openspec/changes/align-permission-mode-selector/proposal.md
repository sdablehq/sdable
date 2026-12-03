# 由 Agent 能力驱动 Composer 权限选择

## Why

权限控件已复用共享弹出选择器，但仍先枚举全部权限，并默认选择 `approveForMe`。Cursor、OpenCode 不支持此模式，切换后保留的无效选择会使发送按钮和 Enter 被禁用，要求 Human 手工纠正 Composer 创建的不兼容组合。

## What Changes

- 保留权限、Agent 共用的无边框弹出选择器、键盘交互与下一轮权限快照。
- 权限选项直接来自 Host 声明的 Agent 能力，只展示受支持的模式。
- 在权限状态拥有者处由当前能力与 Human 偏好派生实际选择，界面、发送门禁和提交参数共用同一结果。
- 当前偏好不受支持时，仅可选择明确受支持的 `requestApproval`；不得自动选中 `fullAccess`。能力缺失时不展示虚构选项，并阻止提交；能力恢复后重新派生选择。
- 替换 Current 中“保留不支持选项，等待 Human 修正”的 Composer 行为；Host 协商、残余权限处理与运行中 Turn 的快照保持既有合约。

## Impact

- 受影响 Spec：`agent-input-presentation`。
- 实现边界：Composer 权限状态、共享选择器、提交入口及既有浏览器 fixture。
- 不改变 Provider 能力声明、权限模式含义或原生协商失败语义。
- 本次属于外部手工治理施工；验证和 commit 不代表 SDable Human Definition 确认、Accept、Current 推广或发布。
