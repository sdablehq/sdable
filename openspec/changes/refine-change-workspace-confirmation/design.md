## Context

当前 Board、Rail 和 Detail 均由前端投影现有 Core 状态，但各自维护独立间距。Draft 操作区用 `confirmedDraftRevisions` 暂存 checkbox 结果，再要求 Human 单独点击 Approve & Run；该本地状态既不是 Core 回执，也不冻结 Revision，形成了无权威含义的中间操作。

## Goals / Non-Goals

**Goals:**

- 用现有组件和设计 token 收敛展示边界。
- 让非空 Change 成为 Draft 唯一内容性准入条件，Human 在 Dialog 中直接决定是否推进当前 Revision。
- 保持 Git、Change Stage、Session、Candidate 和 Human Accept 权威不变，同时把 Definition 与验证设施降为可选能力。

**Non-Goals:**

- 不新增 Draft 或 Running 子状态、风险原因枚举或强制 Plan MCP。
- 不削弱 Workspace 安全、Revision CAS、精确 Candidate、Requirement 证明或 Human Accept 的既有权威边界。

## Decisions

1. 删除 `confirmedDraftRevisions` 与 checkbox，只保留待确认 Draft 引用。Dialog 确认后直接调用既有 Approve & Run；Draft 编辑后的 revision 由 Core CAS 失败关闭。
2. 机械资格只检查 Change 内容非空。当前 Revision 没有受控 Agent 方案确认时显示一条统一风险提醒，但 Human 确认后直接推进；系统不按 Definition、`specKeys` 或 Spec impact 组合建立场景。
3. Board 卡片删除摘要 DOM，而非只用 CSS 隐藏，避免不可见内容继续影响可访问树与布局。
4. Header 对齐复用 `--workspace-header-height`；Detail 的 Git 检查、Tab 和正文共同使用页面水平 inset，Git 标签复用 Stage 标签的中等圆角视觉语言。
5. Stage Line 已完整表达当前 Stage，因此删除 page header、阅读状态和空时间栏。Git 检查沿用现有加载与 Dialog 状态，但只在 `general` Tab 的正文中组成独立 group。
6. Stage Line 是只读生命周期投影：节点使用非交互元素，已到达节点与加粗进度线共同表达流转，最前端的填充节点即当前 Stage。节点尺寸、基础线宽、进度线宽和节点顶部偏移由同一组局部 CSS 变量计算共享中心线，不再以独立 `top` 数值近似对齐。
7. Detail Tab 继续使用 `.is-active`；按钮统一为 11px/700，选中短横线由按钮伪元素覆盖在 nav 的既有底边上。移除 background 与 hover selector，保留 focus ring。
8. Detail Header 删除 `context` prop 与对应 paragraph；Chat 继续通过 `chatWorkspaceHeading` 计算并展示 Session context，两者不共用显示开关。
9. `specImpacts` 仅在存在经过验证的 Definition 时作为只读工作投影；缺失 Definition 不再产生“待验证/零影响/有影响”的治理状态，也不影响 Approve & Run。
10. Frozen Change 是 Running Agent 的默认指令。Attempt 不要求 Plan Revision 0；Agent 可以直接执行，只有实际需要协作时才在已持久化的 Chat 中追加问题、修订与 Human 决定，不新建 Plan 实体或 MCP 前置。
11. Requirement 集合是可选保证开关。空集合不要求 Evidence、Service、Preview、截图或 Candidate Gate；非空集合继续复用精确材料基础上的可信 Evidence 与可选 Gate 证明。
12. 全局执行就绪不再预检所有可选设施。每个 Operation 只在实际调用时检查自己的物理前置条件，并保留可操作诊断与恢复回执。
13. 分类审计只删除不改变执行语义的场景枚举。`RequirementKind` 区分 OpenSpec 派生保证与 Human 直接维护的可视结果，`EvidenceSource` 与 `EvidenceAdmission` 分别记录产生者与是否可满足 Requirement，都会改变写入、权限、信任或验收，因此保留；Draft 风险原因、Spec impact 待验证/零影响分类和 RiskyRunning 不进入模型。
14. Change 顶层固定为详情、讨论、执行。详情在全部 Stage 固定使用 Plan、Requirements、公共；执行由 Attempt 投影 Workspace、Requirement 验证与可选 Service/Preview。详情中的 Frozen Requirements 与执行中的验证分别回答“承诺什么”和“本次如何证明”，但继续共享同一 Requirement/Evidence 权威记录。
15. Human 日常界面不投影内部身份摘要。Workspace 只展示真实路径与打开操作；Attempt、Workspace、Candidate、Runtime instance 和 Material Basis 身份继续供 Core、Host、Agent context 与诊断使用。

## Risks / Trade-offs

- [卡片信息密度降低] → 权威详情仍可通过打开 Change 查看，本次明确只保留标题。
- [确认增加一次中断] → 仅保留一次绑定当前 Revision 的 Approve & Run Dialog；Agent 方案 MCP 和 Requirement 都不是必经步骤。
- [窄窗口可用宽度降低] → 保留既有响应式断点，并在断点内同步缩小 inset。
- [轻量 Change 不产生形式化保证] → Candidate 与 UI 明确投影空 Requirement 集合，最终仍由 Human 查看精确 Diff 并执行 Accept；系统不得把“无声明保证”描述成“已证明所有行为”。

## Migration Plan

持久化字段采用向后兼容读取并停止生成旧 Direct Definition；旧 Definition 与 Evidence 记录保留为历史事实，但新的 Draft 准入、Running 和 Candidate 谓词不再读取旧分类作为门禁。
