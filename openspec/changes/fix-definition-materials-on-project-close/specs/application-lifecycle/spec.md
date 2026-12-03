## ADDED Requirements

### Requirement: 项目关闭使用原激活权限收束 Definition 方案材料

项目关闭进入 Quiescing 后，Host SHALL 使用原关闭操作绑定的项目激活权限取消已接纳的 Definition 方案材料工作，并在释放项目数据前完成必要的材料清理及原方案执行结算。正常退出 SHALL 等待该收束结果。项目数据访问和必要的 Git 清理核查 SHALL 在普通业务和进程准入关闭后仍可由原收束流程执行。

#### Scenario: 正常退出收束 Definition 方案材料

- **WHEN** 正常退出接纳已打开项目的关闭并使其进入 Quiescing
- **THEN** Host SHALL 使用原关闭操作的恢复权限核查并收束其已接纳的方案材料工作，有待处理的执行时保存实际终态，无待处理工作时完成该核查
- **AND** 新项目业务 SHALL 保持不被接纳，退出只有在确认项目完整关闭后才可成功

#### Scenario: 方案材料收束失败后重试原关闭

- **WHEN** Definition 方案材料清理或必要结算失败，且 Human 明确重试原退出
- **THEN** Host SHALL 报告原关闭失败，在重试时使用同一项目激活权限重新核查并收束剩余工作
- **AND** Host SHALL 保留已保存结果，继续拒绝新项目业务，且 SHALL NOT 重新启动原方案生成
