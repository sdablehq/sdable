# 使用官方 CUA 原生 SDK

## Why

Tauri Bundle 自行实现 CUA MCP 握手、JSON-RPC framing、请求配对、超时和进程清理，仓库已有的协议 fixture 也把这套自有传输作为验证对象。用户要求替换这些实现，并明确授权迁移至 CUA 自身的官方原生 SDK。

## What Changes

- 删除手写 MCP transport 与可达旧入口，改由固定 `@trycua/cua-driver@0.28.2` 连接 Host 的同版本 embedded driver。
- 保留 Host 的目标身份、capability manifest、进程登记、租约和共享桌面责任；保留上游工具参数与完整结果。
- 随 Tauri Bundle 交付官方 SDK、所需 runtime 和 macOS arm64 原生库，不依赖源码 checkout。
- 验证 SDK 调用、失败与关闭、无重放、重新连接、独立打包及受影响 Agent 路径。

## Scope

Current `preview-runtime` 为行为权威；本 delta 修改其 Cua 接入和会话实现约束并新增 SDK 分发要求。相关 active `show-preview-agent-indicator` 仍拥有指示器的拟议行为，本次不改其 UI 或扩展能力。没有持久格式修改。实现与测试不代表 Current promotion、Human Accept 或发布。
