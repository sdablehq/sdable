## ADDED Requirements

### Requirement: 新增 Change 讨论按 Spec 影响直接处理

在未绑定 Subject 的 Changes Project Session 中，Human 明确要求落实具体工作后，Agent SHALL 检查相关 Current Spec、active Change 和实现。确认需要新增、修改或删除 Requirement／Scenario 时 SHALL 直接准备完整 Review。确认行为契约不变时 SHALL 直接修改和验证。具备会话工作区工具时保留独立成果，等待 Human 要求后才提交或合入。没有该工具时沿用原有的精确提交约定。两条路径 SHALL 不要求工作方式选择。若影响仍无法确定，Agent SHALL 说明缺少的事实并仅作必要澄清，确认前不写入或提交。空材料目录、改动大小和未找到 Spec SHALL NOT 作为无影响的证明。

#### Scenario: 明确影响 Spec 时直接生成完整方案

- **WHEN** Agent 检查后确认当前工作需要新增、修改或删除 Requirement／Scenario
- **THEN** Agent SHALL 告知具体影响，读取 OpenSpec instructions 并准备完整 Review。专用确认前 SHALL 不创建或启动 Change

#### Scenario: 已确认无 Spec 影响时直接修改

- **WHEN** Human 已明确要求落实且 Agent 确认行为契约不变
- **THEN** Agent SHALL 直接修改并完成相称验证，无需工作方式 modal。具备会话工作区工具时 SHALL 在独立工作区执行，提交与合入取决于 Human 的指示。现有原生权限仍适用

#### Scenario: Spec 影响不确定时澄清具体事实

- **WHEN** 目标明确但检查后仍缺少影响判断所需事实
- **THEN** Agent SHALL 说明缺口并作最少澄清，SHALL NOT 以工作方式选项代替事实或先写入

#### Scenario: 具体修改目标仍不清楚

- **WHEN** Agent 尚不能确定目标或期望结果
- **THEN** Agent SHALL 只询问最少阻塞问题，SHALL NOT 写入、创建 Change 或提交

### Requirement: Project Session 直接修改并提交

Human 明确要求落实且确认无 Spec 影响后，Agent SHALL 在当前 Changes Project Session 的 Project Workspace 内完成已授权修改、相称验证及获准的 Git 提交。存在会话工作区工具时 SHALL 使用该工具定位独立工作目录，只有 Human 要求时才提交或合入。Agent SHALL 先检查实际仓库、branch/HEAD、工作区与暂存区。提交 SHALL 仅包含本任务改动。已有改动不可安全拆分时 SHALL 保留现场并报告阻塞。系统 SHALL 复用 Agent 原生文件/命令与既有权限机制，不创建 Change、Attempt 或额外执行器，不改变当前 Session 归属或权限模式。

Agent SHALL 根据实际文件、命令和 Git 结果报告成功、失败或未知。失败恢复 SHALL 复用同一 Session 的明确继续意图，并先核对真实状态。SHALL 不从当前请求推断后续任务授权、不盲目重放编辑或重复 commit。直接修改期间一旦确认真实 Spec 影响，SHALL 停止直接提交并改为完整方案，保留已有工作。

#### Scenario: 当前 Session 完成直接修改

- **WHEN** Human 明确要求落实当前任务且已确认无 Spec 影响，当前连接没有会话工作区工具且所需原生操作获准执行
- **THEN** Agent SHALL 在该 Project Workspace 完成修改、必要检查和仅含本任务的 commit，并返回实际修改、验证和 commit 身份
- **AND** SHALL 不调用 Change 创建或生命周期推进工具，不将 commit 表述为 Ready、Accept 或发布

#### Scenario: 存在独立工作区工具

- **WHEN** 当前 Session 有独立工作区工具，Human 已授权直接实现，尚未要求提交或合入
- **THEN** Agent SHALL 在活动工作区中完成编辑与验证，告知用户成果仍在独立工作区，保留未提交编辑
- **AND** 工具不可用或创建失败时 SHALL 说明阻碍，禁止切回源目录写入

#### Scenario: 已有改动与本次提交隔离

- **WHEN** 修改前存在已暂存或未暂存的其他改动
- **THEN** Agent SHALL 保留其文件与暂存内容，在获准提交时只提交本任务可明确归属的文件或补丁
- **AND** 不能安全拆分时 SHALL 报告具体阻塞，不覆盖、回退或混入已有改动

#### Scenario: 提交失败和结果未知后继续

- **WHEN** 编辑、验证或 commit 失败，或命令中断导致 commit 结果未知
- **THEN** Agent SHALL 保留已有编辑并报告实际阶段与诊断，不宣称完成
- **AND** 明确继续时 SHALL 先读取 HEAD、日志、暂存和工作区结果，只补做未完成步骤，不绕过失败检查或重复提交

#### Scenario: 后续发现真实 Spec 影响

- **WHEN** 简单或直接路线继续检查时确认需要新增、修改或删除 Requirement／Scenario
- **THEN** Agent SHALL 说明新发现并准备完整 Review，SHALL 不继续简单创建或直接 commit
- **AND** 已有编辑 SHALL 保持可见，不静默回退、不当作已经确认的方案
