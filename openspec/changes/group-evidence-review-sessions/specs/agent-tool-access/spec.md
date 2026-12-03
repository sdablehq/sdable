## ADDED Requirements

### Requirement: 会话能力组合由统一声明注入

Host SHALL 从已有 Session 的真实身份、委派来源和复核绑定推导能力组合，以一处有限声明驱动本次涉及的上下文指令、工具装配与调用资格。根工作会话 SHALL 获得既有普通能力、委派与 Ready 提交资格；普通子任务 SHALL 获得既有任务能力、父通信和只读 Ready 查询；reviewer SHALL 仅获得精确复核上下文、能力发现和专用结论提交。阶段、Subject、权限及领域版本条件 SHALL 继续由所属模块校验。

能力组合 SHALL 为现有权威事实的运行时推导，不新增持久角色、Agent 自报权限或通用可编辑授权配置。显示在主 Session 下 SHALL 不授予委派 ownership 或执行权限。工具目录 SHALL 继续由实际注册工具产生。

#### Scenario: 三类会话获得一致的上下文与工具
- **WHEN** 根工作会话、普通子任务或 reviewer 开始 Turn
- **THEN** Host SHALL 按统一能力声明注入对应上下文及工具，不向子任务提供 Ready submit，不向普通会话提供 reviewer 上报
- **AND** reviewer SHALL 不获得普通工作工具、Human 交互、委派或额外写入许可

#### Scenario: 直接调用不能绕过能力声明
- **WHEN** 调用者绕过目录或使用旧工具描述调用无资格的 Ready submit 或 reviewer 上报
- **THEN** Host SHALL 复用同一能力声明拒绝，保留稳定错误身份与具体诊断
- **AND** 合法工具继续执行原领域准入，不因已声明能力跳过当前阶段或材料校验
