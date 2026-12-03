# 统一测试准备与原生框架执行

## Why

测试按历史核查批次积累独立构建、浏览器启动和恢复分支，Catalog 重复选择同一测试后又需要适配器合并执行。当前功能是测试范围，历史事故和假想状态不是新增测试的依据。

## What Changes

- JS/TS 用例使用 Vitest 原生发现、projects、fixtures、hooks、筛选与结果；浏览器驱动不再拥有第二套测试运行入口。
- 初始化统一准备选中范围所需材料、服务和公共夹具，测试仅消费；可变数据仍隔离，重启等被测动作不当作初始化去重。
- 删除纯语言规则证明和历史现场专用恢复条件；保留当前支持行为所需的最小测试。
- Catalog 仅组织范围、跨执行器预算和 Scenario 关联；同一原生测试不因多个关联重复执行。
- Rust 原生测试、真实 macOS Host 主线程与外部 Agent 是明确的执行边界，保留所需驱动，准备与结果仍接入统一入口。

## Capabilities

### Modified Capabilities
- `release-verification`: 原生测试组织、统一初始化和执行边界。

## Impact

替代 `adopt-vitest-native-execution` 对 Playwright 独立套件的保留决定。删除测试库内历史施工报告及特定版本 Host producer，历史提交仍由 Git 保存，运行时冻结材料不改写；删除依赖一次性私有导出的旧浏览器消费者及专用配置，当前行为由统一 Vitest owner 用例承担，不保留第二 JS runner。产品/quality 解耦的并行工作已按用户授权 stash，恢复时须基于本次最终组织重新适配。
