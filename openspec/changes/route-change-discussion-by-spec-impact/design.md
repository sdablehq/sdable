# 设计与施工边界

## 现状与最小责任边界

- 取消全局生命周期提示中的路线问答。仅未绑定 Subject 的 Changes Project Session 装配 `session/project-work.md`。
- project_definition.rs 已按 documents 是否存在分流简单 Draft 和完整 Review，完整路径复用精确确认、验证、物化及失败恢复。
- session_context.rs 为未绑定 Change 的 Project Session 使用注册项目源目录；原生工具和权限由既有 ACP/Provider 路径提供。权限模式名称不能被解释为材料只读，也原生批准由 Provider 与 Host 权限边界处理。
- 通用 sdable_request_user_input 已支持 2–3 选项、同一工具调用继续、取消、Session 隔离与历史回答。无需新增业务 discriminator、路由工具或自建执行器。

最小实现是让 Agent 直接按影响分流并使 Changes 总体 currentTask 与之相容。Host 不通过关键词、文件数量或扩展名推断 Spec 影响。复用现有原生执行与审批语义；若真实验证发现实际接线缺口，只修当前路径所属边界，不扩大到无关 Runtime 或存储重构。

## 进入条件与分流

进入条件是当前 Human 明确提出需要落实的具体工作，Session 为 Changes、无 Subject，且当前不是已绑定 Draft/Running 的工作。只点开空白会话、普通探讨、否定、引用或假设不触发方案或写入。

Agent 检查相关 Current Spec、active Change 及实现，不扫描无关模块。判断依据是是否改变 Requirement／Scenario 的语义；行数少、文案改动、空材料索引或暂未找到 Spec 都不能证明无影响。不增加必须填写的“无 Spec 影响声明”。

| 已有证据 | 处理 |
| --- | --- |
| 确定涉及 Requirement／Scenario 增删改 | 告知实际影响，通过现有准备和候选提交工具注册完整 Review |
| 已确认不改变行为约定 | 直接修改、验证并 commit |
| 检查后仍有未确定的 Spec 影响 | 说明并澄清缺失事实，确认前不写入或提交 |

具体目标或影响事实不足时只问阻塞问题。Human 暂缓时继续讨论，等其重新提出请求。

## 方案与执行边界

### 完整方案

沿现有路径读取当前 OpenSpec instructions，通过候选提交工具注册完整 Review。只纳入真实需求与 Spec 差量；未知影响不制造 Requirement。等待专用确认；确认后的创建与物化由 [change-definition Current](../../specs/change-definition/spec.md) 规定，Host 直接执行；设计与证据保留在归档。生成失败不自动降级简单创建；恢复使用原确认和原 Draft。

### 简单方案

Human 明确请求简单方案时，展示标题和 Description，说明目标、范围与预期结果。等待对展示内容的明确确认，再使用现有简单创建路径。

### 直接修改并 commit

确认行为契约不变后，Agent 使用当前 Session 提供的 Project Workspace 和现有原生文件/命令工具。修改前检查实际仓库、branch/HEAD、工作区与暂存区已有改动；仅处理已授权的本任务内容。实施、相称检查、检查 staged diff、按文件或补丁精确提交遵循仓库现有规则；不得把已有改动纳入本次 commit。

- 操作沿用原生权限、Project／Workspace 与角色边界。
- 与已有改动无法安全拆分时保留现场并报告具体阻塞；不覆盖、不回退他人内容、不创建混合提交。
- 编辑、验证或 commit 失败时报告真实步骤与诊断，保留已有文件变化。commit 结果未知时先检查 HEAD、日志、暂存和工作区，确认是否已提交，避免重复提交或重做编辑。
- 发现真实 Spec 影响时停止直接路线，说明影响并准备完整方案；已有编辑保持可见，不静默回滚或将其作为已确认方案。
- 结果包含实际修改摘要、验证结果与成功 commit 身份；commit 只证明 Git 提交，不产生 Change、Attempt、Candidate、Ready、Accept 或发布。

不添加独立“直接修改”状态机、审批台账或恢复存储。失败与继续沿既有 Session/Turn 和真实文件/Git 状态处理。

## 与 Current 及 active Change 的关系

本 Change 删除 Current 的“方案生成前由 Human 选择深度”，替换为按影响分流；保留普通讨论、明确目标、方案确认、创建后物化失败恢复等边界。agent-tool-access 的通用交互使用 align-codex-approval-boundary 的完整拟议文本，通用问答与自动分流独立。

本 Change 的分流实施沿用原完整 Review、简单创建和 Agent 原生权限接口，未提高数据版本；2026-10-14 起完整 Review 的确认后保存接口及必要存储变化转由 save-confirmed-definition-in-host 负责，该保存边界已于 2026-10-15 按明确指令推广 Current。原生 App 与真实 Agent 验证缺口仍独立记录，不从代码提交推断通过。

## 文件所有权与实施顺序

1. 协调 Agent：拥有本 Change 方案、delta、coverage 和 verification；先完成方案与结构校验。
2. gpt-6.1-sol 编码 Agent：拥有本任务 prompts、Changes currentTask、必要的工具说明、相关契约/浏览器/真实 Agent 测试与公共文档的定向更新。先移除旧固定深度邀请，再实现新规则，不保留旧强制提问入口。
3. 协调 Agent：只读审查实现与 staged diff，协调修改，运行/核对必要验证、更新证据，最后按明确文件列表提交。

共享文件由编码 Agent 单一持有；协调 Agent 不并行修改其实现。无关失败只记录与报告，不扩张修复。没有新增行为文件需要大规模拆分；若触达 900 物理行触发条件，先按实际职责重新评估。

## 验证范围

- OpenSpec 严格校验、完整 Requirement/Scenario 保留、active delta 一致性和 Proposed coverage。
- 真实 Codex/ACP 结合隔离仓库：有影响直接准备并提交候选，无影响直接编辑并精确提交，影响未知时保留现场，发现影响后停止直接路线，commit 失败后显式重试。
- 原生提交验证包含预先存在的 staged/unstaged 无关修改；核对提交树、父提交与剩余工作区，不只信 Agent 的最终文字。
- 真实 Agent 测试使用合成用户输入和原生审批响应，不宣称 Human 审核、原生 App 或其他 Provider 已验证。
- 完整 Core/Host 与前端构建如需执行，统一走既有 Catalog；独立 live 保留自身环境准备。静态 prompt 断言不能替代真实 Agent 行为。
