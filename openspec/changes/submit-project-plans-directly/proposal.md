## Why

完整方案 create/edit 当前交接给另一个 Agent 起草。方案候选、确认与工具请求仍沿来源会话及轮次定位。关闭路径等待旧方案生成执行的持久结算，连同未证明清理的 ACP 连接成为关闭门禁。用户需要当前 Agent 直接提交内容，并主动决定每个 Session 展示哪些方案。

## What Changes

- Project 拥有方案及版本。完整内容通过一次 create/edit 调用校验后原子登记。create 返回 planId；edit 使用 planId，不要求预期旧版本。
- Session 和方案使用独立的多对多展示关联；成功创建或编辑时记录认证来源 Session；已知目标的 Human 命令直接按 Project 或 Change 处理。展示关联不授予或限制方案读写权限。
- 方案上下文与 Session 上下文完全独立；显式读取按 Project 和 planId 获取同一版本，关联不会装配聊天数据或注入方案正文。
- 删除完整方案的独立 Agent 起草和专用候选提交生产入口，不创建新的生成执行。保留精确 Human 确认和既有 Change 的修订入口。
- 未提交或未通过的内容及展示关联不阻挡 App 或 Project 关闭。原有真实运行资源仍由现有生命周期 owner 核验。

## Capabilities

### Modified Capabilities

- `change-definition`: Project 所有权、直接提交、版本和展示关联。
- `agent-tool-access`: 直接 create/edit、Project 资格校验、请求重放及会话的用户关联意图。
- `agent-conversation-presentation`: Session 按关联展示计划，保留确认操作和既有 Change 修订。
- `application-lifecycle`: 区分业务记录、有限提交及真实资源关闭责任。

## Impact

Core 方案存储和确认、Host 的工具和关闭编排、桌面方案入口。首发存储范围由 `purify-first-release-project-plans` 定义。沿用现有方案内容格式。本 Change 不实施 `adopt-latest-openspec-plan` 的材料格式与验收策略替换。
