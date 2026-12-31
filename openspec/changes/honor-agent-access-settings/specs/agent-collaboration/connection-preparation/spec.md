## ADDED Requirements

### Requirement: 内置 CLI 按入口采用用户确认的启动配置

系统 SHALL 对 Codex CLI、Claude Code CLI 和 OpenCode 区分探测得到的默认程序和显式配置。版本探测、原生登录、账户刷新、模型发现和工作启动 SHALL 使用同一程序、参数、环境与适用的原生账户目录。显式错误不得静默改投。

#### Scenario: 改用指定程序再还原
- **WHEN** 用户在连接行保存命令、前置参数、非敏感变量与环境继承选择
- **THEN** Host SHALL 校验版本冲突、保护参数边界、使旧观测失效，重启仍按原值启动，清空覆盖后恢复发现来源

#### Scenario: 选择原生账号目录
- **WHEN** 用户登记、改名、切换、撤下 Codex、Claude 或 OpenCode 目录或改用系统默认
- **THEN** Host SHALL 让后续原生操作使用选择的目录，不读取或删除原生密钥，拒绝过时结果，认证密钥仍只由系统钥匙串管理
- **AND** Codex 单独列举模型 SHALL 沿用所选认证来源，不能套用其他环境密钥

#### Scenario: 修改使用中的连接
- **WHEN** 变更有效启动配置、替换密钥或移除自定义入口
- **THEN** 活动 Turn 期间 Host SHALL 拒绝影响它的变更，已连接时界面 SHALL 要求确认，单纯改名保留原绑定

### Requirement: 管理 Agent 可用性和受管组件

系统 SHALL 保留停用入口的已保存选择并禁止新调用，恢复后允许重新准备。

#### Scenario: 停用显式选择
- **WHEN** 工作入口引用已停用 Agent
- **THEN** 系统 SHALL 拒绝显式启动并允许回设置修复，默认列表继续沿用既有资格规则

#### Scenario: 移除托管组件
- **WHEN** 用户确认移除单个已安装组件
- **THEN** 系统 SHALL 仅撤下对应闲置的托管副本，保留外部程序、凭据与历史，可通过同一行重新安装
