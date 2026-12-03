## 1. 展示投影

- [x] 1.1 将 Board 卡片展示区收敛为标题并添加内缩分隔线，通过展示 contract test 验证摘要 DOM 已移除
- [x] 1.2 对齐 Board 与 Discussion Rail Header 并缩小 Change 分组间距，通过样式 contract test 验证共享高度 token
- [x] 1.3 统一 Detail 内容区与 Board 卡片的外层水平边距，并统一 Detail Git 检查、Tab 和正文边距、移除重复标题，通过展示 contract test 验证结构与样式
- [x] 1.4 调整 Draft Git branch、HEAD/Observed 标签和首段轨道，通过 Git 展示 contract test 验证
- [x] 1.5 删除 Stage Line 下方重复状态并将 Git 检查移入 Draft 公共 group，通过 Detail contract test 和实际页面验证唯一归属
- [x] 1.6 放大加粗 Detail Tab，并以黑色选中态、灰色未选中态和主横线上的粗短横线表达选择，通过样式 contract test 与实际计算样式验证
- [x] 1.7 删除 Detail Header title 下方的 context 小字并保留 Chat context，通过 Header contract test 与实际 DOM 验证
- [x] 1.8 移除 Detail 当前页面卡片之后的灰色卡片形底板，通过样式 contract test 验证不再投影底板背景与圆角
- [x] 1.9 将 Contract Markdown 二级标题放大 8px，并让非 Cancelled Stage Line 不再预留空的右侧分支列，通过 Markdown 与 Detail contract tests 验证
- [x] 1.10 将 Board 与 Detail 卡片圆角收敛到同一个语义 CSS 变量，并通过跨表面 presentation contract test 禁止局部数值回退
- [x] 1.11 移除 Detail 当前页面卡片的 box-shadow 外描边，保留唯一 1px 实线边框，并通过 Detail presentation contract 验证普通与 Cancelled 路径零残留
- [x] 1.12 将 Detail 当前页的 1px 边框改为通用灰色 token，将 Plan edit icon 移到左对齐文案右侧，并收紧 Spec 选项排列

## 2. Draft 二次确认

- [x] 2.1 删除确认全部 checkbox，将所有具备机械资格的 Approve & Run 请求统一送入 Revision 绑定 Dialog，确认后直接推进
- [x] 2.2 为当前 Revision 有无 Agent 受控方案回执提供不同的中英文确认文案，并通过 locale/typecheck 验证键一致
- [x] 2.3 通过 contract test 覆盖非空 Change 确认直达执行、Definition/Spec 不形成硬阻断和 checkbox 零残留

## 3. 验证与收束

- [x] 3.1 运行 OpenSpec strict validation、受影响 contract tests、typecheck 与视觉检查
- [x] 3.2 审查范围与零残留后创建只包含本次改动的 Git commit

## 4. Draft Plan 与 Spec 原子更新

- [x] 4.1 调整 Contract 标题、编辑与讨论布局，并为 Markdown h2 增加正文分隔间距
- [x] 4.2 补齐 Spec 标题，以全量 checkbox + 正文 flex 列表替代 impact 文案
- [x] 4.3 将 checkbox 单击收敛为一次完整 Spec 集合更新，并在保存期间锁定整个区域、投影动效与 reduced-motion 状态
- [x] 4.4 修复 Draft 语义更新错误比较 Workspace base ref 的根因，并覆盖遗留 Active Workspace 回归
- [x] 4.5 让已验证 Definition 的 Spec impact 投影为 checkbox 选中基线，并删除 Spec 标题旁的重复 edit icon
- [x] 4.6 运行 OpenSpec strict validation、Scenario coverage、Core tests、Detail contracts 与 typecheck

## 5. Detail 字号与 Requirement Markdown

- [x] 5.1 将 Detail 页面可见文字的最小字号收敛为 `3rem`
- [x] 5.2 复用现有 Markdown renderer 投影 Requirement 正文与 Scenario，并验证强调符号不再直译

## 6. Requirement 创建投影

- [x] 6.1 将 Requirement 序号改为两位数字，并将新增可视结果入口收敛为方形加号与等宽行内编辑器
- [x] 6.2 验证绿钩保存、红叉取消及既有 Enter 保存路径复用原有 Draft Requirement action

## 7. Scenario 关键字对齐

- [x] 7.1 将展开 Scenario 的关键字起点与 Requirement 主文案对齐，并为 WHEN、THEN、AND 使用统一宽度 block
- [x] 7.2 验证关键字右侧正文形成一致左边线且普通无关键字 Scenario 不被强制分列

## 8. Requirement 新增入口位置

- [x] 8.1 将 Draft 新增入口移到 Requirement 列表底部，并移除编辑 input 的独立 focus outline
- [x] 8.2 验证入口顺序、保存/取消行为和外层卡片边界保持不变

## 9. 受影响 Spec 只读投影

- [x] 9.1 删除 Draft 创建与 Detail 的关联 Spec checkbox 及 Detail 保存入口，只保留验证后 `specImpacts` 的只读展示
- [x] 9.2 只展示实际派生的 Spec impact；未有投影时使用单一中性空态，不建立待验证/零影响分类
- [x] 9.3 复用系统 success/warning token 表达 Added/Modified，同时以符号和文字保持非颜色语义
- [x] 9.4 更新双语文案与展示 contract test，运行 OpenSpec strict、相关 tests、typecheck 和 build

## 10. Cancelled Detail 工作区投影

- [x] 10.1 从 Cancelled 的 Detail section 与 Tab 策略中移除依赖活跃 Workspace 的“工作”入口
- [x] 10.2 运行 OpenSpec strict、Detail contract、typecheck 与 build，并审查零残留

## 11. Stage Line 只读流转投影

- [x] 11.1 移除 Stage 节点按钮与 `CURRENT` 文案，以已到达节点填充和加粗进度线表达当前流转位置
- [x] 11.2 让节点、基础线和加粗进度线共享计算中心，并通过 Detail contract、OpenSpec strict 与实现检查验证

## 12. Draft 与 Definition 治理纯化

- [x] 12.1 将 Approve & Run 资格收敛为非空 Change，统一二次确认并删除 `specKeys`/Definition 组合硬阻断
- [x] 12.2 删除 Direct Definition、零 Spec 影响伪造和无 Spec 声明正则门禁，保留可选受控 Definition 写入
- [x] 12.3 让 Agent 方案确认只影响当前 Revision 的风险文案，不创建 Running 子状态或执行前置步骤

## 13. Running 通用执行路径

- [x] 13.1 让 Frozen Change 成为 Attempt 默认指令，验证无 Plan Revision 的 Agent 可直接工作
- [x] 13.2 为真实执行摩擦复用受管 Session 的持久 Chat 记录 Human 决定，不新建 Plan 实体或 MCP 前置
- [x] 13.3 将可选 Service、Preview 和 OpenSpec 前置检查移动到实际 Operation，不再全局阻止 Approve & Run

## 14. 可选 Requirement 保证

- [x] 14.1 保留空 Requirement Candidate，且不要求 Evidence、Service、Preview、截图或 Candidate Gate
- [x] 14.2 保证非空 Requirement 继续要求当前材料基础上的完整可信 Evidence 与适用 Gate
- [x] 14.3 审计 Requirement/Evidence 分类：仅保留会改变产生者、信任或证明语义的分类，删除其他平行分类

## 15. 模型验证与收束

- [x] 15.1 更新 Scenario coverage 与受影响 Core、Tauri、前端 contract tests
- [x] 15.2 运行 OpenSpec strict、coverage、Core/Tauri、typecheck、build、零残留与 `git diff --check`
- [x] 15.3 审查 staged diff，确认未混入并发工作并创建单一治理边界 commit

## 16. 稳定 Change 详情与 Attempt 执行视图

- [x] 16.1 将顶层导航固定为详情、讨论、执行，并让无 Attempt 的 Draft 保留可解释但不可进入的执行入口
- [x] 16.2 将全部 Stage 的 Detail 固定为 Plan、Requirements、公共，冻结后保持只读且不按 Stage 重排
- [x] 16.3 提取 Attempt 执行工作区，只展示克制的 Workspace 路径/打开操作、Requirement 验证与可选 Service/Preview
- [x] 16.4 从详情 Requirements 跳转并定位执行验证，覆盖 Evidence 内容、适用性、限制与 Human admission 且不复制 Requirement
- [x] 16.5 运行 OpenSpec strict、Scenario coverage、受影响前端 contracts、typecheck、build、文件行数与 scoped diff 检查

## 2026-09-26 明暗主题实现协调

- [x] 复用共享 card / overlay 角色；light 保留浅投影，dark 使用无装饰阴影的表面层级
- [x] 定向实现与回归证据汇入 [统一视觉验证记录](../unify-application-visual-system/verification.md)
- [ ] 完整安装版视觉验收及生命周期收口继续独立处理；Current 未推广

## 阅读编号边界同步（2026-10-15）

随阅读条款推广，本 Change 的“Change Detail 使用统一内容边界”只同步两处编号范围：两位编号用于平铺列表，R Tabs 遵循其专属约定。其他布局差量和待验任务继续 active，本次没有整体推广本 Change。
