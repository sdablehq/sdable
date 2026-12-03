## ADDED Requirements

### Requirement: Project 源目录换绑按管理身份原子提交

Human SHALL 明确选择新目录并同意换绑同一 Project。Registry 拥有 Project 身份和当前绑定，Host 项目生命周期 owner 拥有旧绑定的退出围栏，Git 只提供选定目录确为现有仓库的必要事实。旧源目录、用户文件、仓库历史和 Project 稳定身份 SHALL 保留。换绑本身的授权范围 SHALL 限于替换源绑定及其派生观察。

#### Scenario: 旧来源不可用或新来源有材料变化

- **WHEN** 新目录具备同一受管 Project 身份且可证明为本次选择的现有仓库，旧目录不可用，或任一来源的 HEAD、分支、工作树材料或非必要 Git 观察已变
- **THEN** Host SHALL 在原项目作用域内核对并结清与旧绑定存在真实冲突的使用，Registry SHALL 原子替换原绑定
- **AND** 换绑 SHALL 不依赖打开或修复旧目录、不依赖扫描成功的 Git 历史或 Git 回执；业务重新打开仅在绑定提交后按原准备合约独立结算

#### Scenario: 新来源归属不符或原绑定提交未确认

- **WHEN** 新目录不属于同一 Project、已归属其他身份、旧绑定仍有未确认写入，或 Registry 提交失败或响应丢失
- **THEN** 所属 owner SHALL 保留原绑定和真实冲突，或读回已提交的新绑定结果
- **AND** 重试 SHALL 以同一 Project、原绑定及确认的新目录核对实际结果，不覆盖后续换绑，不删除任一目录，也不把普通打开失败视为换绑回滚
