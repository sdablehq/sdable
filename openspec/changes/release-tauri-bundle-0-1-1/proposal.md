2026-10-07 状态：产品差量已完整推广到 [Current](../../specs/managed-component-delivery/spec.md)，证据见 [推广记录](../reorganize-delivery-workspaces/current-promotion.md)。本 Change 保留实际用户 App 的交付和观察待办，不再包含 Proposed 产品条款。下述为初始目标与边界。

## Why
本机已安装的 Tauri Bundle 0.1.0 与其签名 Catalog 产物仍使用 Service 协议 1，且没有 service-bundle/protocol.json。当前 Host 要求 Service 协议 2 和资源协议 2，因此配置读取在执行 Bundle 之前失败。打包候选也仍为 0.1.0，既有递增升级规则无法提供修复版本。

2026-10-06 只读诊断确认：旧归档、Catalog 与安装记录的 SHA-256 相同；归档和安装目录均缺少协议声明，入口均只接受协议 1。故修复归属 Bundle 发布材料，不是项目配置或 Host 校验回退。

## What Changes
- 单独交付 Tauri Bundle 0.1.1，复用现有完整打包入口，包含匹配的 Service 协议 2、资源协议 2、配置与执行材料。
- 同步 Tauri 的发布单元版本、打包版本、发布说明和签名 Catalog 候选；App 与 Web 版本及已有 Web 产物不变。
- 经已有升级入口验证真实旧 0.1.0 到 0.1.1 的路径，以及不完整或不兼容候选在发布前失败并保留原安装。
- 明确区分当前配置发现、旧冻结引用、下一次运行解析与历史事实；不补写旧协议文件、不改历史身份、不自动迁移配置或启动运行。

## Impact
- Current：managed-component-delivery 的「Preview Bundle 独立版本与发布」「Preview 可用版本由签名 Catalog 决定」「Preview Bundle 由 Human 明确安装并原子发布」「Bundle 版本不可用是预期配置状态」。
- active Change：遵循 guard-preview-bundle-uninstall 的活动安装与占用约束；遵循 clarify-preview-runtime-configuration 的冻结配置和下一次启动语义；复用 render-service-configuration-schemas 的 schema、templates、validate 与 Agent 发现入口。
- 工程范围：Tauri 发布元数据、必要的交付验证、此 Change。仅在同一交付根因证据要求时修改打包实现，发现其他阻塞须报告而非顺手修复。
- 发布目的地是当前 App 实际使用的本地签名 Catalog。远程公开发布、Human Accept、Current 推广不由本 Change 的构建或测试成功推定。
