> 2026-10-15 部分推广记录：“Attempt 日志区分尚未产生与读取失败”完整 Requirement（3 个 Scenario）已随 Attempt 系统契约推广至 Current，原 active 差量中的对应条款已移除。其他 Requirement 继续 Proposed。下文原实施记录和未验证边界保留为历史，不因本次推广改写通过结果；详见推广记录。

# 修复 Preview worker 材料路径与首次日志读取

## Why

原生 App 已安装 Tauri 0.1.1，Attempt 冻结引用与安装 digest 相同，但 Tilt worker 用项目资源根重新推导 Bundle 安装目录，误报「Preview Bundle is not installed」。进程未启动时 runtime.log 尚不存在，日志读取器把此状态返回为错误，页面每秒读取并产生新的通知。

## What Changes

- 启动方从既有 Bundle Registry 获取共享安装目录，经受管进程环境传给 worker；worker 的运行目录仍来自 Project RunSpec。
- 日志尚无游标且文件尚未生成时返回空批次；已有游标后文件消失、权限或其他真实读取失败继续保留错误。
- 增加分离目录、失败关闭、显式重试及首次日志产生的回归。

## Capabilities

### New Capabilities

无。

### Modified Capabilities

- workspace-runtime：明确 worker 材料与资源路径各自归属、首次日志读取的空状态。

## Impact

不更改 RunSpec、owner 或 RuntimeStore 的持久结构，不复制共享材料，不改冻结 Bundle 身份。guard-preview-bundle-uninstall 的卸载保护、encapsulate-tilt-supervision 的封装计划继续由原 Change 拥有。实现采用外部工具施工，工程测试、原生 App、真实 Agent 和 Human Accept 分别记录；本 Change 不推广 Current。
