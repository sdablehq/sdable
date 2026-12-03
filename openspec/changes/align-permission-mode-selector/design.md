# 权限能力投影设计

## 问题归集与责任边界

| 现象与触发条件 | 最早错误环节及证据 | 统一处理 |
| --- | --- | --- |
| Cursor、OpenCode 在默认权限下不能发送 | ProjectEntry 固定选择 approveForMe，而两个 Provider 的 supports 明确排除它 | 由当前 Host 能力与偏好派生有效权限 |
| 菜单展示 Agent 无法执行的模式 | AgentPermissionSelection 先构造三项再禁用不支持项 | 按 supportedModes 生成选项，文案仅负责显示 |
| 仅过滤菜单仍可能提交旧值 | 同一权限还流向 Session actions 和 Turn 输入 | 在共同状态拥有者派生，界面和提交共用结果 |

Host 的 Provider mapping 继续拥有支持范围；Renderer 仅拥有 Human 偏好与其能力投影。真实 Session 的原生协商仍由 Host 执行，失败不在 Renderer 降级重试。

## 复用与成熟模式

复用 ModelSelector 的受控弹出菜单及现有模型能力选择的派生方式。React 官方文档建议保留选择身份，在 render 中从当前候选计算实际选择，避免 Effect 同步产生另一份状态和短暂错配：<https://react.dev/learn/you-might-not-need-an-effect#adjusting-some-state-when-a-prop-changes>。

权限偏好仍在 ProjectEntry 持有，resolveAgentPermissionSelection 是无状态投影：偏好受支持则使用偏好；否则仅选择受支持的 requestApproval；均不满足时返回空选择。fullAccess 只能来自 Human 的明确选择。能力恢复后可重新使用仍保存且重新受支持的偏好。

## 提交与恢复

同一派生值传入 AssistantThread、AssistantComposer 和 Session actions。缺失能力时阻止鼠标、Enter、队列、新 Session 和消息修订入口提交。选择变化只影响后续输入，已接纳 Turn 和已构造的提交保持原权限快照。原生协商失败、队列接纳与草稿恢复继续复用既有路径。

## 验证边界

既有浏览器 fixture 运行生产组件和实际 Session actions，以明确的 Host 能力和 IPC fixture 证明初始权限、切换、缺失与恢复、界面和提交一致性以及活动 Turn 快照。它不能替代安装的原生 App 或真实 Agent 验证；两者必须分别记录，不凭 fixture 推断完成。
