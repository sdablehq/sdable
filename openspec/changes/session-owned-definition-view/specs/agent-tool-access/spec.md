## MODIFIED Requirements

### Requirement: 会话装配使用权威环境并保持调用准入

系统 SHALL 从既有 Session 范围、当前绑定 Change 阶段和实际 Agent 执行身份形成装配环境，并按工具各自适用的“场景、阶段、Agent 类型”规则装配工具。组内视图 SHALL 按各自已声明的业务事实独立解析；方案视图 SHALL 仅依据当前 Session 的持久方案记录装配。无绑定 Change 时阶段 SHALL 保持不适用；主执行、委派执行和独立评审 SHALL 从真实 Session 关系与触发来源派生。Agent、界面选择或工具参数 SHALL NOT 自行声明身份、阶段或扩大范围。

三项分类 SHALL 只决定工具装配及其他确实依赖该事实的入口。既有 Provider 能力协商、领域操作限制、材料可读性和 Human 决策 SHALL 继续由所属责任模块提供并收窄结果，SHALL NOT 被升级为第二套权限状态。每次实际工具调用 SHALL 仍校验原 Session、Turn 及当前业务事实；先前被展示或注册 SHALL NOT 代替当次准入。

#### Scenario: 同一阶段的主执行与委派执行

- **WHEN** 同一 Running Change 的主执行与委派执行分别取得工具
- **THEN** 主执行 SHALL 按现有资格获得委派管理及 Ready 提交入口；委派执行 SHALL 只能向父会话通信并查询已有 Ready 回执，不取得再次委派或提交整项 Ready 的入口
- **AND** 两者仍 SHALL 受各自真实 Session、任务范围和原领域准入约束；直接调用被禁止操作 SHALL 在写入前拒绝

#### Scenario: 独立评审保持固定范围

- **WHEN** Host 建立独立 Evidence Review 会话
- **THEN** 装配 SHALL 仅提供既有评审结论提交和能力发现入口，并保留固定评审输入与只读工作边界
- **AND** 即使该会话关联 Running Change 或来源工作会话，也 SHALL NOT 获得普通工作、通用问答、方案写入、Ready 提交或委派工具

#### Scenario: 场景不同且没有 Change 阶段

- **WHEN** Changes 总体会话与 Settings 会话都没有绑定 Change，且均为主执行
- **THEN** 装配 SHALL 根据真实场景分别提供已有方案或设置工具，阶段 SHALL 不被补作 Draft 或 Running
- **AND** 读取或提及另一 Subject SHALL NOT 改变工具范围或视图归属

#### Scenario: 展示后权威状态发生变化

- **WHEN** 工具已被注册后原 Turn 结束，或者 Stage、目标范围、资格或权限发生变化，随后收到旧调用
- **THEN** 原执行边界 SHALL 按当前事实拒绝不再允许的调用，并保留原请求归属及真实错误
- **AND** 系统 SHALL NOT 为使旧调用成功而恢复已失效入口、重绑到新 Turn 或自动重放

#### Scenario: 环境读取失败或身份无法确认

- **WHEN** 当前装配所需的范围、阶段或执行身份读取失败或无法确认
- **THEN** 系统 SHALL 保留具体失败并拒绝依赖该事实的新增入口，不假定主执行、当前阶段或全部组适用
- **AND** 已有合法只读材料 SHALL 按原读取契约保留；显式重读成功后仅更新同一会话的装配，不启动任务、不重放工具或推断 Human 决策
