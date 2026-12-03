# 统一维护源码的 TypeScript 边界

## Why

原有严格检查只覆盖部分应用与配置源码，Node 运行时、工程工具、工作台和大量测试没有共同的检查入口。单独运行某个编译域不能证明仓库源码已被完整检查，隐式 any、索引缺失和可选属性差异因此可以越过工程检查。

本 Change 收敛源码、类型来源、检查入口与分发接线，保持已有产品行为。范围依据用户确认的完整迁移方案；发现的旁路问题仅记录，不自动修复。

## What Changes

- 将日常维护的 JS/MJS/JSX 源码迁为 TS/TSX，删除对应旧源码入口；源码使用 Node.js 24 执行，分发继续提供原有 JavaScript 路径。
- 应用、Node 工具和运行时、测试、工作台分别配置编译环境，共享严格检查基线。
- 统一生成类型新鲜度、各编译域诊断、实际源码覆盖和未迁移 JavaScript 检查，开发命令、Catalog、构建与相关打包入口复用该实现。
- 复用已有 Schema、Rust 合约、模块类型与分发器，保留运行输入、输出、错误身份、恢复语义及原有测试断言。
- 冻结历史解码器保持路径和字节；固定外部驱动程序 fixture、第三方和内容寻址生成材料保留既有身份。
- 在工程验证中检查源码及分发入口、子进程、资源位置和正式产物隔离，保留基线失败与未验证边界。

## Capabilities

### New Capabilities

无。本次为行为不变的工程迁移，使用 OpenSpec 标准的 `skip_specs: true` 声明空产品差量。

### Modified Capabilities

无。复用 Current `release-verification` 的工程策略绑定，以及 active `build-test-workbench` 的迁移与产物边界；不推广 Current，不改写其他 active Change。

## Impact

影响 TypeScript 配置、维护源码、工程检查、构建分发接线、Catalog 路径和对应文档。工程策略为 `source-maintainability` 与 `release-artifact`，不创建虚构产品 Scenario。Catalog、Run Store、Core 和 Human 的权威边界保持不变。

迁移中发现的 Cua fixture 缺失真实协议字段已按单独授权在 `da1d80c3a` 修正；运行时协议校验保留。其余旁路事项见 [迁移发现记录](../../../docs/refactor/typescript-migration-follow-ups.md)。
