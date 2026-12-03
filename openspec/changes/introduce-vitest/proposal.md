# 引入 Vitest 工程基础

## Why

为后续统一规划 TypeScript 测试接入提供已固定版本、独立配置和统一命令入口。本次只准备框架，尚无用例接入。

## What Changes

- 在既有测试工程包 `@sdable/quality` 中固定 Vitest 版本，复用 pnpm 工作区依赖管理。
- 增加 `quality/vitest.config.ts` 和根入口 `pnpm test:vitest`；配置以仓库为 root，运行环境为 Node。
- `include` 暂为空，避免自动发现现有 Node、Playwright 测试；没有用例时维持非零退出，不产生通过结论。

## Capabilities

### New Capabilities

无。通过 `skip_specs: true` 声明本次仅为工程基础设施准备，不创建产品 Scenario。

### Modified Capabilities

无。沿用 `release-verification` 中“工程检查没有产品 Scenario”的边界。既有测试文件、Catalog、Runner、Coverage、Playwright 和 Rust 执行路径保持原样。Vitest 到 Catalog 的结果适配和用例迁移由后续接入规划决定。

## Impact

变更限于测试依赖、配置和命令入口，不进入产品运行时。验证范围和实际结果见 [verification.md](verification.md)。本次使用外部开发工具实施；commit 不代表 SDable Ready、Human Accept、合并或发布。
