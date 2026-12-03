# 统一长操作进度与精确应用方案修订

状态：Proposed。

## Why

Approve & Run、Accept、应用启动与更新已有各自的进度展示。完整方案保存把执行状态放在审阅弹窗内，采纳修订则只等待调用。现有进度还有列表与关系图切换、重复说明和各入口不同的详情交互。

修订提交已经在 MCP 校验文档并持久化结果。Human 采纳时仍多次读取 Project 范围的会话数据，重建临时 worktree，反复扫描 Git 状态并重读目标文件集。这些操作超出采纳所需的精确身份、目标写入与恢复边界。

## What Changes

- 用一个共享进度弹窗呈现显式长操作，提供横向节点线和纵向时间线两种布局。同一执行只呈现一种布局。按操作清单分批迁移应用生命周期、项目和工作区、Change、Preview 及组件维护入口。
- 复用现有内联进度承载 Agent Turn、执行中的检查等附属工作。进度外观和详情规则共享，后台刷新不自动打开模态。
- 完整方案保存接入现有 Definition 保存 Action。修订采纳使用原交互和提案身份，显示真实应用进度，接续保持独立结果。
- 修订分为 MCP 提交校验和 Human 采纳应用。采纳精确读交互和提案，对需要写入的目标使用已校验的字节和元数据直接发布，保留目标防覆盖、批准事务和部分失败恢复。

## Capabilities

- `change-definition`：明确修订采纳复用已校验结果、直接发布精确目标，删除确认时的整 Project 交互读取及重建材料 worktree。
- `managed-execution`：共享关系投影、独立进度弹窗的适用边界和两种布局。
- `application-visual-system`：四段布局、固定高度详情和末端状态操作位。

## Related Changes

- `govern-execution-progress` 继续负责 Host 真实步骤和结果回读。该提案使用同一来源。
- `session-owned-definition-view` 与 `compact-definition-revision-review` 继续负责方案阅读、精确版本和决策入口。
- `application-exit`、`app-update`、`project-management`、`storage-compatibility`、`ready-acceptance`、`preview-runtime` 和 `agent-connection` 保留各自接纳、真实状态、退出与恢复语义。具体入口和布局见设计。
- `unify-application-configuration` 继续拥有 App 更新配置及设置中的下载进度。独立弹窗覆盖安装与重启，签名下载仍可在设置中后台完成。
- 精确文件应用只替换 DefinitionRevision 的已校验发布路径。完整新方案保存仍按其独立材料合约执行。
