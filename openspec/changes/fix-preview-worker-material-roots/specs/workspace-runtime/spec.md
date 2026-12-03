## ADDED Requirements

### Requirement: Attempt worker 分离共享材料与项目运行目录

Host SHALL 从应用共享 Bundle Registry 向受管 Attempt worker 明确传递材料安装目录。worker SHALL 使用冻结 Service Bundle 引用在该目录校验材料，并继续使用所属 Project 的资源根存放运行身份、回执与日志。SHALL NOT 从项目运行目录推导共享安装目录或复制材料以掩盖路径错误。

#### Scenario: 共享安装与项目资源根不同
- **WHEN** 已安装 Bundle 的共享目录与 Attempt 所属项目运行目录不同
- **THEN** worker SHALL 读取共享材料并在项目资源根执行，冻结 Bundle 身份校验仍生效

#### Scenario: 材料位置缺失或引用不匹配
- **WHEN** worker 未收到有效绝对材料目录，或该目录缺少冻结引用的材料
- **THEN** 启动 SHALL 明确失败，不回退到项目目录或其他安装，不把服务标记为 Ready
- **AND** 已有项目运行资源仍可按原 owner 边界清理

#### Scenario: 停止后显式重新启动
- **WHEN** Human 停止运行并显式重新启动同一 Workspace
- **THEN** 新代 worker SHALL 使用当前共享材料位置和既有冻结规则，保留项目隔离与旧运行记录，不自动重试失败服务
