## Why

Change Board、Discussion Rail 与 Change Detail 目前采用互不一致的内容密度和边距规则，Draft 的“确认全部”把二次确认与真正的 Approve & Run 拆成了两个连续操作。后续实现又把 Definition、关联 Spec、Service 和证明设施组合成多条准入路径。需要把展示层级和治理模型共同收敛为一套由 Human 批准、Agent 灵活执行、按需启用 Requirement 保证的最小路径。

## What Changes

- Board 卡片以标题及对应活跃 Discussion Rail 分组的身份色标表达 Change 身份，并以左右内缩的分隔线区分内容区与操作区；身份色标的分配规则由 `link-change-identity-colors` 定义。
- 缩小 Discussion Rail 中 Change 分组间距，并让 Rail 顶部与 Board Header 等高。
- 统一 Change Detail 的外层边距；移除重复内容标题和 Tab 顶边；让 Tab、Git 检查与内容遵循同一内缩边界。
- 删除 Stage Line 下方重复的 Stage 阅读状态与空时间信息，并将 Draft Git 检查移入「公共」Tab 的独立 group。
- 放大并加粗 Detail Tab；以黑色选中文字和主横线上的粗短横线表达当前选择，未选中使用灰色且不提供 hover 视觉变化。
- 删除 Change Detail 顶部标题下方的 context 小字，同时保留 Chat Workspace 的 Session context。
- 调整 Draft Git 历史中的 branch 文案、HEAD/Observed 标记和提交轨道端点。
- 收敛 Draft Plan 的标题/编辑/讨论布局；Spec 与 Definition 仅作为可选工作材料展示，不再形成准入分类。
- 删除创建与 Draft Detail 中孤立的关联 Spec checkbox；影响范围不正确时必须回到完整 Contract 修订，而不是通过外部选择使 Definition 与 Requirement 投影失效。
- 删除“确认全部” checkbox；所有非空 Draft 统一进入当前 Revision 的二次确认弹窗，确认后直接推进。
- 受控 Agent 方案确认只决定 Dialog 是否展示统一风险提醒，不是执行前置条件；Human 可以批准任何非空 Revision。
- Frozen Change 是 Running 的默认指令；Agent 可以直接执行，或在出现真实摩擦时按需记录方案修订。
- Requirement、Service、Preview、截图、Evidence 与 Candidate Gate 均为按需保证能力；Requirement 为空时不启动仅用于证明的设施，Requirement 存在时仍按当前精确基础完整证明。
- 将 Change 顶层稳定为详情、讨论、执行：详情在全部 Stage 保持 Plan、Requirements、公共顺序；执行在 Attempt 成立后承载克制的 Workspace 路径、Requirement 验证和可选 Service/Preview。
- 将 Frozen Requirements 与 Attempt 验证分开投影，隐藏 Human 无需读取的内部 ID、Material Basis 和 Candidate 摘要，并复用同一 Requirement/Evidence 权威记录。

## Capabilities

### New Capabilities

- `change-workspace-presentation`: 定义 Board、Discussion Rail 与 Change Detail 的一致展示层级和间距。

### Modified Capabilities

- `change-definition`: 明确机械资格检查、Human 二次确认和 Revision 失效之间的边界。
- `managed-execution`: 允许 Running 直接执行 Frozen Change，并提供可选的通用方案修订旁路。
- `managed-workspace`: 将隔离 Workspace 绑定到已批准 Change，而不是 Definition 或可选验证设施。
- `trusted-evidence-candidate-gate`: 让 Requirement 成为可选保证开关，并在集合为空时取消额外证明负担。

## Impact

影响 Change Board、Session Rail、Change Detail、Change Execution、Draft 创建表单、Draft 操作区、Approve & Run、Definition materialization、Attempt 执行、Candidate 密封、双语文案、contract tests 与 OpenSpec coverage；不新增生命周期 Stage、Requirement 副本或风险分类。

## Superseded Delta

原 `preview-runtime` 的 readiness 自动探测差量已由 `enforce-entity-owned-read-projections` 替代：Draft 身份和可见性变化只读取事实；外部检查由显式操作或真实执行发起。其余差量继续有效。

## Navigation supersession

详情／讨论／执行导航与执行内 Tab 布局已由 `unify-change-workspace` delta 替代。保留本 Change 的非导航能力与既有证据来源；旧导航测试记录仅作为历史，不代表新结构验收。
