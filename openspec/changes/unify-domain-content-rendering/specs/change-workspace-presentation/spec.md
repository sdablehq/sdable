## MODIFIED Requirements

### Requirement: 启动记录只投影实际依赖
系统 SHALL 在 Change 的记录页提供执行记录入口，覆盖 approveAndRun、resumeChange、startPreview、stopPreview，并与即时进度复用执行内容；内容 SHALL 使用唯一的步骤列表，并在步骤详情中按 ActionStep.dependsOn 展示实际依赖；未知依赖或循环 SHALL 显示异常且不得虚构依赖。失败步骤及其阻塞后继 SHALL 突出。

#### Scenario: 并行步骤汇合
- **WHEN** 两个步骤无彼此依赖且共享后继
- **THEN** 后继的步骤详情 SHALL 列出两个实际前置步骤，列表顺序 SHALL NOT 被解释为两者彼此依赖
- **AND** 内容 SHALL NOT 额外绘制同一组步骤的依赖图，未声明的依赖 SHALL NOT 展示

#### Scenario: 查看部分依赖及损坏关系

- **WHEN** Human 查看跨分支的部分依赖，或记录含失效引用、重复身份及循环
- **THEN** 有效关系 SHALL 按原计划展示，不增加全组等待；无效关系 SHALL 明确提示异常并保留可读事实
- **AND** 切换列表与依赖视图 SHALL 不修补历史、不重放工作，也不将派生阻塞写成持久步骤状态
