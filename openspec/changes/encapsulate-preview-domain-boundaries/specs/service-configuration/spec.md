## ADDED Requirements

### Requirement: Service 写命令只表达配置意图
Human 与 Agent SHALL 经同一配置意图合约提供名称、Bundle 身份和不透明配置。Host SHALL 使用当前活动 Bundle 校验并推导执行属性；保存时版本与派生字段 SHALL 只读。配置更新 SHALL 保留已有关系。

#### Scenario: 当前材料校验配置
- **WHEN** Human 或 Agent 创建或更新 Service
- **THEN** Host SHALL 解析当前材料并返回保存身份和修订，不要求版本、摘要、presentation 或 timeout
- **AND** 创建 SHALL 不附带依赖，更新 SHALL 原子保留已有关系

#### Scenario: 旧完整对象写入被拒绝
- **WHEN** 新配置命令收到含版本、摘要、派生字段或依赖集合的旧查询对象
- **THEN** SHALL 明确拒绝，不保留通用完整对象保存入口或静默忽略字段

#### Scenario: 配置更新与关系编辑分别完成
- **WHEN** 配置和关系编辑先后发生
- **THEN** 后续合法配置更新 SHALL 保留最新关系，过期修订 SHALL 被拒绝且不部分写入

### Requirement: Catalog 独立维护依赖关系
Catalog SHALL 用连接或断开单个依赖的意图维护唯一图，在同一所属写入边界校验修订、节点和 DAG 并更新相关资格。关系操作 SHALL NOT 读取 Node、Bundle 或修改专属配置。

#### Scenario: Bundle 不可用仍可断开依赖
- **WHEN** 已有连线而相关 Bundle 缺失、升级或配置不可执行
- **THEN** 合法断边 SHALL 只改变关系与相关资格，图、表单、Agent SHALL 读取相同结果

#### Scenario: 循环或缺失节点被拒绝
- **WHEN** 连接会引入循环、自依赖或悬空引用
- **THEN** SHALL 拒绝并保留原图与配置

#### Scenario: 关系修订冲突
- **WHEN** 操作携带过期 Service 修订
- **THEN** SHALL 拒绝且保留最新事实，重新读取后可以重试

#### Scenario: 断边后配置仍引用依赖
- **WHEN** 专属配置仍引用已断开的依赖
- **THEN** 断边 SHALL 不改写该配置；后续启动 SHALL 在所属配置或依赖准入边界明确拒绝
