# 按交付物组织工作区与发布依赖

状态：Proposed；用户确认设计后已实施工作区与交付重组。实际结果、保留失败及未验证范围见 [验证记录](verification.md)；Current 推广与远端发布尚未执行。

## Why

当前 App、Web Preview、Tauri Preview 已分别产出制品，但 JS/TS 仍共用根 package，产品输入分散在脚本、资源目录与许可证准备中。发布检查再用 `release/impact-rules.json` 重复维护文件到发布单元的关系。新增真实输入可能漏登；修改映射本身不能消除产品之间的隐式构建依赖。

本轮已确认的具体表现包括：Tauri 打包因未准备 App 使用的 Codex Connector 许可证而失败；Service 入口依赖 Tauri Provider，而 Provider 又依赖 Service 运行模块；产品打包和发布影响检查分别手写输入。问题首先属于构建目标及依赖所有权，不能靠扩大路径匹配规则解决。

## What Changes

- 以已确认的三个产品发布单元、Tilt 固定上游资产、按 Agent 分别版本化的 Connector 为起点，确定内部共享包、产品私有代码和工程工具的所有权。
- 为 JS/TS 建立 pnpm workspace、包内 TS 项目和显式依赖；继续使用 Cargo 与 Swift 的原生项目关系。
- 产品拥有构建入口、暂存输出、许可证闭包、资源和版本。根目录只负责发现与编排，停止从根依赖全集装配每个产物。
- 先消除 Service 共享层对具体 Tauri Provider 的反向依赖，再迁移调用方；保持既有协议、存储格式、错误身份和正式产物的入口契约。
- 从包/原生目标及实际资源依赖产生发布影响，最终删除逐文件发布映射及其检查入口；不以另一张路径表替代。
- 产品发布意图与共享包依赖影响分开：依赖变化可要求验证，不自动代表 Human 已决定发版或 Accept。

## Capabilities

### New Capabilities

无。本 Change 是行为不变的工程重组，使用已有 `skip_specs: true` 声明，不创建虚构产品 Requirement。

### Modified Capabilities

无。本 Change 复用 Current `managed-component-delivery`、`agent-connection`、`preview-runtime`、`storage-compatibility` 与 `release-verification` 的相关 Scenario。

Tilt 独立下载及资产复用由既有 [deliver-managed-components](../deliver-managed-components/proposal.md) 的 delta 拥有。Connector 独立候选及客户端兼容维护由既有 [Connector Change](../bind-codex-connector-to-sdable-release/proposal.md) 的 delta 拥有。本轮同步修订这两个 Proposed Change，并对齐 owner 初始化 Change 的共享 Tilt 缺失条款；不在本工程 Change 复制其产品规则，也不推广 Current。

## Impact

本次实施涉及产品根目录、包依赖、TS 配置、Cargo 路径、Swift/资源输入、构建和发布脚本、Catalog 定位与工程说明。本次已实施的工程重组只为实际 Connector 建立 npm 制品，仓库内共享库不变成对外 SDK。后续新增的 `@sdable/connector-catalog` 数据包按 [统一连接器发布差量](../bind-codex-connector-to-sdable-release/specs/release-verification/spec.md) 独立版本化，并复用本 Change 的发布单元与输入归属机制；该目录包尚未实施或发布。

本轮交付 [设计](design.md)、[有限任务批次](tasks.md)、[覆盖计划](coverage.md)、工程实现和 [验证记录](verification.md)。原 0.1.1 失败记录保留，后续签名材料与真实安装验证分别登记；工作区、锁文件和独立产品脚本随实施更新。未执行远端发布、合并或 Human Accept。
