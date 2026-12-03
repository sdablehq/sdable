# 测试输入的事实归属与陈旧引用失效

状态：Proposed；仅处理测试工程和资源装配，不改变产品行为，不推广 Current。

## Why

旧版本、目录和路径问题并非同一个全局配置遗漏。当前构造重复维护所属模块事实，历史输入混入当前类型，动态资源引用绕过依赖检查，三者需要分别约束。

## What Changes

- 当前 fixture 使用所属模块的构造、完整类型和目标版本声明；当前升级链复用实际登记。
- 历史输入和数字相邻边界保持独立，业务 payload、失败原子性、响应丢失和二次启动预期不由当前实现生成。
- 修正已确认的测试资源与入口引用，复用包依赖、语言编译与 Catalog 的源文件准入，不新增测试调度框架。
- 将可识别的解释器入口、Node 测试文件及 Cargo manifest 纳入现有 Catalog 结构校验，缺失入口及空匹配不可成为成功证据。

## Capabilities

### New Capabilities

无。使用既有 `skip_specs: true`；工程规则依附既有工程策略，不创建虚构产品 Scenario。

### Modified Capabilities

无。复用 `release-verification`、`storage-compatibility` 和 `change-history` 的现有行为与适用 active delta；细节见 coverage.md。

## Impact

限于测试构造、历史 fixture 解释、测试资源引用和现有 Catalog 准入。生产 cleanup 的路径身份缺陷、原生环境与真实 Agent 验收单列，不作为 fixture 修正处理。开发过程仍由外部工具执行；commit 不代表 Ready、Human Accept、Current 或发布。
