## REMOVED Requirements

### Requirement: 方案生成前由 Human 选择深度

**Reason**: 固定方案深度二选一由按 Spec 影响直接分流替代。

**Migration**: 当前新工作使用“新增 Change 讨论按 Spec 影响直接处理”；历史问题和答案保持原样，不能被重新解释为直接编辑授权。

## MODIFIED Requirements

### Requirement: Discussion 只因明确 Human 请求准备 Definition

系统 SHALL 在普通 Chat 保持 discussion，SHALL NOT 因处于 Draft、对话结束或 Agent 判断方案有帮助而自动请求 Definition Review。Agent SHALL 依据当前 Human 消息的完整语义识别具体工作与方案请求；否定、引用、举例及假设 SHALL NOT 被视为请求或确认。未绑定 Subject 的 Changes Project Session 中，Human 已明确希望落实的工作 SHALL 按 Spec 影响选择处理方式；其他 Session SHALL 沿既有角色和阶段约束处理明确方案请求。具体目标不清楚 SHALL 只询问最少阻塞问题。UI、admission 和 prompt SHALL 遵守同一 Human 意图归属，SHALL NOT 引入关键词猜测确认的分类器。

#### Scenario: 普通讨论与否定引用

- **WHEN** Human 只讨论潜在目标、否定落实或生成方案，或引用他人生成方案的语句
- **THEN** Agent SHALL 保持讨论，Host SHALL NOT 因 Turn admission 建立 Definition Action
- **AND** Agent SHALL NOT 从这些内容推断直接修改或 commit 的授权

#### Scenario: 明确方案请求

- **WHEN** Human 明确请求总结为方案、形成 Definition 或总结为 Change
- **THEN** Agent SHALL 仅准备 Human 请求的方案；已有 Draft 的正式 Definition 请求 SHALL 沿既有完整 Review 路径准备，缺少阻塞事实时只询问该事实
- **AND** 请求 SHALL NOT 构成对尚未展示方案的确认

#### Scenario: 新增 Change 讨论充分时总结并邀请生成

- **WHEN** Changes 总体无 Subject 的 Chat 已明确目标、范围、预期结果及关键约束，但 Human 仍在讨论
- **THEN** Agent SHALL 保持讨论，可总结并邀请 Human 明确下一步；SHALL NOT 自动转入实施分流、创建 Definition 或修改工作区
- **AND** Human 明确要求实施后 SHALL 按 Spec 影响直接分流，无需另选工作方式

#### Scenario: Human 暂缓生成

- **WHEN** Human 拒绝、暂缓或撤回本次工作请求
- **THEN** Agent SHALL 继续讨论，SHALL NOT 每轮重复邀请；仅在实质进展或 Human 重新表达意图后再次询问

## ADDED Requirements

### Requirement: 新增 Change 讨论按 Spec 影响直接处理

在未绑定 Subject 的 Changes Project Session 中，Human 明确要求落实具体工作后，Agent SHALL 检查相关 Current Spec、active Change 和实现。确认需要新增、修改或删除 Requirement／Scenario 时 SHALL 直接准备完整 Review；确认行为契约不变时 SHALL 直接修改、验证并提交。两条路径 SHALL 不要求工作方式选择。若影响仍无法确定，Agent SHALL 说明缺少的事实并仅作必要澄清，确认前不写入或提交。空材料目录、改动大小和未找到 Spec SHALL NOT 作为无影响的证明。

#### Scenario: 明确影响 Spec 时直接生成完整方案

- **WHEN** Agent 检查后确认当前工作需要新增、修改或删除 Requirement／Scenario
- **THEN** Agent SHALL 告知具体影响，读取 OpenSpec instructions 并准备完整 Review；专用确认前 SHALL 不创建或启动 Change

#### Scenario: 已确认无 Spec 影响时直接修改

- **WHEN** Human 已明确要求落实且 Agent 确认行为契约不变
- **THEN** Agent SHALL 直接修改、相称验证并提交本任务，无需工作方式 modal；现有原生权限仍适用

#### Scenario: Spec 影响不确定时澄清具体事实

- **WHEN** 目标明确但检查后仍缺少影响判断所需事实
- **THEN** Agent SHALL 说明缺口并作最少澄清，SHALL NOT 以工作方式选项代替事实或先写入

#### Scenario: 具体修改目标仍不清楚

- **WHEN** Agent 尚不能确定目标或期望结果
- **THEN** Agent SHALL 只询问最少阻塞问题，SHALL NOT 写入、创建 Change 或提交

### Requirement: Project Session 直接修改并提交

Human 明确要求落实且确认无 Spec 影响后，Agent SHALL 在当前 Changes Project Session 的 Project Workspace 内完成已授权修改、相称验证和精确 Git 提交。Agent SHALL 先检查实际仓库、branch/HEAD、工作区与暂存区；提交 SHALL 仅包含本任务改动。已有改动不可安全拆分时 SHALL 保留现场并报告阻塞。系统 SHALL 复用 Agent 原生文件/命令与既有权限机制，不创建 Change、Attempt 或额外执行器，不改变当前 Session 归属或权限模式。

Agent SHALL 根据实际文件、命令和 Git 结果报告成功、失败或未知。失败恢复 SHALL 复用同一 Session 的明确继续意图，并先核对真实状态；SHALL 不从当前请求推断后续任务授权、不盲目重放编辑或重复 commit。直接修改期间一旦确认真实 Spec 影响，SHALL 停止直接提交并改为完整方案，保留已有工作。

#### Scenario: 当前 Session 完成直接修改

- **WHEN** Human 明确要求落实当前任务且已确认无 Spec 影响，且所需原生操作获准执行
- **THEN** Agent SHALL 在该 Project Workspace 完成修改、必要检查和仅含本任务的 commit，并返回实际修改、验证和 commit 身份
- **AND** SHALL 不调用 Change 创建或生命周期推进工具，不将 commit 表述为 Ready、Accept 或发布

#### Scenario: 已有改动与本次提交隔离

- **WHEN** 修改前存在已暂存或未暂存的其他改动
- **THEN** Agent SHALL 保留其文件与暂存内容，只提交本任务可明确归属的文件或补丁
- **AND** 不能安全拆分时 SHALL 报告具体阻塞，不覆盖、回退或混入已有改动

#### Scenario: 提交失败和结果未知后继续

- **WHEN** 编辑、验证或 commit 失败，或命令中断导致 commit 结果未知
- **THEN** Agent SHALL 保留已有编辑并报告实际阶段与诊断，不宣称完成
- **AND** 明确继续时 SHALL 先读取 HEAD、日志、暂存和工作区结果，只补做未完成步骤，不绕过失败检查或重复提交

#### Scenario: 后续发现真实 Spec 影响

- **WHEN** 简单或直接路线继续检查时确认需要新增、修改或删除 Requirement／Scenario
- **THEN** Agent SHALL 说明新发现并准备完整 Review，SHALL 不继续简单创建或直接 commit
- **AND** 已有编辑 SHALL 保持可见，不静默回退、不当作已经确认的方案
