## ADDED Requirements

### Requirement: Git 材料变化由当前交互原位展示

已观察的 Git 材料变化 SHALL 保持业务结果身份。Host SHALL 保留 Git owner 的分类和业务 owner 已确认的效果。桌面 SHALL 在实际使用该结果的入口展示提示，并沿用该入口既有确认与恢复动作，由 Human 选择是否执行。伴随 I/O、权限、执行或必需处理失败的情况 SHALL 保留故障诊断。

#### Scenario: 按钮操作发现旧材料失效

- **WHEN** 用户提交基于已观察材料的命令，而操作判定材料已经变化
- **THEN** 该次操作 SHALL 停在实际边界，在原按钮附近或原对话框内说明变化
- **AND** 该结果 SHALL 不触发全局故障通知、自动重试或自动确认新材料

#### Scenario: 已接纳操作在步骤中发现变化

- **WHEN** 原 Action 或 Accept 回执已经建立且执行中观察到材料变化
- **THEN** Progress SHALL 在所属步骤或原操作结果内显示提示，保留先前已完成的步骤和效果
- **AND** 未确认效果 SHALL 继续按原操作回读，SHALL 不被显示为确定未执行，也不自动重放写入

#### Scenario: 刷新时材料变化

- **WHEN** 当前读取无法取得一致的 Git 材料
- **THEN** 提示 SHALL 显示在所读内容附近，仍存在的上一份完整观察 SHALL 继续按其原身份显示
- **AND** 新观察成功后 SHALL 替换提示，迟到结果 SHALL 不改绑其他目标

#### Scenario: 材料变化与真实故障分别处理

- **WHEN** 材料变化伴随真实读取、写入、回执或处理失败
- **THEN** 真实故障 SHALL 保留所属身份与全局报告资格
