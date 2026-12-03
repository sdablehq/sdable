# execution-workspace/preparation Specification

## Purpose

定义绑定工作区内的项目准备命令、适用回执及重建或失败后的再次准备。回执供服务启动和 Agent 派发确认原工作区已准备，也供显式重试选择实际使用的配置。

## Requirements

### Requirement: 准备回执绑定本次工作区修订

Host SHALL 在核验后的根目录执行 Project 可选准备命令；未配置时记为跳过。准备先于依赖它的 Service 和 Agent，返回 Attempt、路径与工作区基础、命令、Node basis、状态、输出、时间和次数。

#### Scenario: 首次准备或恢复原目录

- **WHEN** 新 Attempt 启动或原 Attempt 恢复
- **THEN** Host SHALL 按项目配置执行；无 Service 也执行。对同一工作区修订已成功或跳过的回执可复用，不因配置随后变化重跑；新 Attempt 采用新设置。

#### Scenario: 准备失败与显式重试

- **WHEN** 启动、超时、非零退出失败或 Host 重启中断
- **THEN** Host SHALL 保留回执和诊断并阻止依赖步骤。显式恢复采用最新项目设置，保存本次命令快照并累记运行次数。

#### Scenario: 重建使原准备回执失效

- **WHEN** 同一 Attempt 已重建工作区
- **THEN** Host SHALL 保存原回执为历史，使用本次恢复接纳的准备配置重新运行或明确跳过。若失败，复用已核验的重建结果并按现设置显式重试，保留目录与故障。

#### Scenario: 隔离的资格测试

- **WHEN** Service owner 请求在独立测试目录执行项目准备
- **THEN** Host SHALL 用同一项目命令先完成准备再允许 Service setup，将失败交还该测试处理。Service owner 记录资格测试失败并让出资源后，由 Git 按固定依据核验和回收临时工作区。测试结果不能成为 Attempt 准备回执。
