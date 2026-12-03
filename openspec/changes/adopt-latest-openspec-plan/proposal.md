## Why

Sdable 将 OpenSpec 的可选 Design 固定为必填，并维护差量投影、修订对比和逐文件回写。小变更因此承担额外材料与状态规则。采用完整方案版本，让 OpenSpec 生成结果、Git 固定材料、Sdable 按 latest 读取和验收。

## What Changes

- 支持应用随附 OpenSpec 默认 `spec-driven` 的完整文档与 delta 范围，包括可选 Design、嵌套 Spec、四种 delta 操作、无 Spec 变更及能力退役元数据。
- 每个方案的 latest 指向最新校验并持久登记的不可变版本；验收清单来自该方案所涉及完整 Spec 的结果，旧版本证据即使内容相同也不计入新版。
- 新建和修订共用完整版本阅读，Tab 由产物身份或路径决定，正文标题用于目录。修订显示待确认版本，省略缺失的可选产物，删除逐行对比与历史版本选择。
- **BREAKING**：删除固定四文档提交协议、delta 到 Requirement 的投影、跨版本匹配/证据复用、方案对比及逐文件投影恢复的生产入口。正常运行只消费新版本合约。
- 独立 worktree 承载起草过程；登记后复用 Git 快照与现有发布/操作回执。执行消费稳定材料，只在材料接纳、版本生效与真实外部效果边界保留必要检查。

## Capabilities

### Modified Capabilities

- `change-definition`：原生方案结果、latest 发布、完整 Spec 解析和整版确认。
- `agent-conversation-presentation`：新建与修订共享 latest 完整阅读。
- `ready-acceptance`：全量版本验收与过期操作拒绝。
- `storage-compatibility`：新版本合约切换及旧事实隔离。

## Impact

涉及 Core 的 Definition/Requirement/Evidence 依据，Host 的方案提交、Git 材料和确认，MCP 读写，以及共享方案界面。复用现有身份、事务、回执、完整 Spec 解析和原生工具，不新增生命周期分类。默认 schema 的支持以随附运行时与实际集成矩阵为界，自定义 schema 和外部 store 拓扑另行演进。

本 Change 是待实施方案。文档校验使用外部开发工具，工程 commit 不代表实现完成或 Human Accept。替换与并行 Change 的具体边界见 design.md。
