## REMOVED Requirements

### Requirement: 当前正式格式是唯一支持基线
**Reason**: 以长期来源与升级规则替代首发规则。
**Migration**: 采用下列新增 Requirement。

### Requirement: 未来数据版本变更按相邻步骤交付
**Reason**: 以长期来源与升级规则替代首发规则。
**Migration**: 采用下列新增 Requirement。

## ADDED Requirements

### Requirement: 已发布格式由版本唯一标识

应用 SQLite 与每个 Project SQLite SHALL 各自拥有唯一数据版本，覆盖全部 SQL schema、约束与序列化 payload。未登记、未知、损坏或更高版本 SHALL 在首次写入前拒绝并保留原件，不执行转换、导入或初始化覆盖。

#### Scenario: 空环境直接建当前格式

- **WHEN** 应用首次创建 App 库与 Project 库
- **THEN** 两者 SHALL 直接以当前格式建立并支持正常读写
- **AND** SHALL NOT 运行历史升级步骤

#### Scenario: 未登记格式拒绝并保留原件

- **WHEN** 准备遇到未登记来源的数据库、文件或 payload
- **THEN** 系统 SHALL 拒绝打开、转换或初始化覆盖，保留原件与结构化诊断
- **AND** SHALL NOT 把旧格式当作通用起始格式、补默认值或声明支持来源

#### Scenario: 未知、损坏或更高版本拒绝

- **WHEN** 来源版本未知、损坏或高于当前格式
- **THEN** 系统 SHALL 在首次修改前拒绝并报告对象与原因
- **AND** SHALL NOT 创建空数据、跳步或静默修复

### Requirement: 数据版本变更按相邻步骤交付

改变已持久化的 SQL 结构、JSON 或其他 payload 语义时，格式 owner SHALL 提升所属一致性单元的版本，同批交付唯一相邻转换、来源与目标校验、不可变步骤身份和测试。Project 数据库的合并检查 SHALL 比较目标分支与候选实际建出的数据库布局；同一数据版本的布局发生改变时 SHALL 拒绝合并。

#### Scenario: 同版本布局变化阻止合并

- **WHEN** 目标分支与待合并版本的 Project 建库入口生成不同布局，数据库版本相同
- **THEN** 合并检查 SHALL 拒绝并报告布局差异；等价的排版变动 SHALL 通过

#### Scenario: 增加版本但没有对应转换

- **WHEN** 变更提高目标数据版本却未登记完整相邻链，或运行计划与发布清单脱离同一执行定义
- **THEN** 接口注册或发布检查 SHALL 拒绝，且正式准备 SHALL 不开始修改该对象
- **AND** 空函数、仅改版本号或未接入生产路径的示例 SHALL NOT 作为迁移实现

#### Scenario: 单步失败停在最近完整版本

- **WHEN** 转换或提交前验证失败
- **THEN** 正式数据 SHALL 保持最近已提交版本
- **AND** 重试或进程重启 SHALL 从正式版本继续，不重做已提交步骤

#### Scenario: 提交完成但调用响应丢失

- **WHEN** 数据与版本已一起提交但回调、日志或 UI 通知未完成
- **THEN** Host SHALL 重新读取正式数据判断结果，SHALL NOT 重复转换

## MODIFIED Requirements

### Requirement: 当前正式格式由存储演进上下文统一拥有

存储演进上下文 SHALL 以归属明确的数据库实例为格式一致性聚合，统一拥有结构定义、事务提交与目标回读。应用库与项目库 SHALL 各自拥有一份编译期定义；Project 实例共享定义但分别持有正式版本与恢复进度。业务 Repository SHALL 只通过打开后交付的访问对象读取当前 payload。已登记来源 SHALL 先在准备期完成相邻升级和回读；业务打开入口只交付当前格式。

#### Scenario: 同库多个对象共同演进

- **WHEN** 一次格式变更同时修改同库多个表或配置 payload，或仅修改其中一个对象
- **THEN** 变化 SHALL 纳入所属数据库的一条相邻步骤，全部受影响数据与库版本在同一事务内提交
- **AND** 业务 revision 与命令去重语义 SHALL 保留

#### Scenario: 项目共享定义但独立准备

- **WHEN** Project A 已准备到当前格式，而 Project B 尚未打开、离线或恢复失败
- **THEN** 两者 SHALL 使用同一份项目库定义，并按各自真实版本与原请求准备
- **AND** 普通 A 的业务 SHALL 不依赖 B 完成

#### Scenario: 非当前格式库在打开前拒绝

- **WHEN** 准备尚未完成，业务打开入口收到旧版 Project 库
- **THEN** 打开入口 SHALL 返回结构化诊断，业务方拿不到访问对象，原件保留
- **AND** SHALL NOT 初始化空库、执行转换或交付部分状态
