## MODIFIED Requirements

### Requirement: 当前正式格式是唯一支持基线

首版 SHALL 只接受当前正式格式。应用 SQLite 与每个 Project SQLite SHALL 各自拥有唯一数据版本，覆盖全部 SQL schema、约束与序列化 payload。非当前格式、未知、损坏或更高版本 SHALL 在首次写入前拒绝并保留原件，不执行转换、导入或初始化覆盖。首发 Project SHALL 直接建立当前方案及其材料存储，省去开发期独立方案关系、独立执行与子域格式历史。

#### Scenario: 空环境直接建当前格式

- **WHEN** 应用首次创建 App 库与 Project 库
- **THEN** 两者 SHALL 直接以当前格式建立并支持正常读写
- **AND** SHALL NOT 运行开发期升级步骤或恢复开发期独立方案执行

#### Scenario: 非当前格式拒绝并保留原件

- **WHEN** 正常打开或维护入口遇到不是当前格式的数据库、文件或 payload
- **THEN** 系统 SHALL 拒绝打开、转换或初始化覆盖，保留原件与结构化诊断
- **AND** SHALL NOT 把旧格式当作通用起始格式、补默认值或声明支持来源

#### Scenario: 未知、损坏或更高版本拒绝

- **WHEN** 来源版本未知、损坏或高于当前格式
- **THEN** 系统 SHALL 在首次修改前拒绝并报告对象与原因
- **AND** SHALL NOT 创建空数据、跳步或静默修复
