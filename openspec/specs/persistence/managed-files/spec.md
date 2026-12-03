# persistence/managed-files Specification

## Purpose

规定库外文件的写入归属、完整发布与中断恢复，使正式文件和读者看到的快照保持一致。读取者依照已提交的快照处理冲突和恢复。

## Requirements

### Requirement: JSON 写入具有唯一归属与明确模式

系统 SHALL 为仍使用 JSON 的 Sdable 自有写入登记业务 owner、作用域、格式与持久化模式。应用与 Project 的权威业务状态 SHALL 收敛至所属数据库；不可变资源/协议、追加诊断、可重建观察以及必要库外引导/发布回执 SHALL 按责任保留文件格式，不得仅按扩展名统一迁库。可变权威文件 SHALL 由唯一逻辑 owner 持有可写快照；调用方 SHALL 通过该 owner 更新，不得另持可写副本。不可变产物、追加记录、缓存及第三方文件 SHALL 按其真实责任使用对应协议，不得被隐式改造为权威配置。

#### Scenario: 应用与项目持久化各有归属

- **WHEN** Host 打开应用设置及两个 Project 的配置
- **THEN** 系统 SHALL 为各范围的数据库和保留 JSON 建立明确 owner；已迁入数据库的业务状态 SHALL NOT 保留普通旧 JSON 读写入口，Project 数据 SHALL 保持物理隔离
- **AND** 其他页面、Agent 与回调 SHALL 复用原 owner，不能构造第二个可写 Store

#### Scenario: 发现未登记的 JSON writer

- **WHEN** 新增或既有代码可写入 Sdable 自有 JSON 状态
- **THEN** 交付检查 SHALL 要求明确其 owner、消费者和持久化模式
- **AND** 未完成登记或存在旁路的写入域 SHALL NOT 被宣称为已统一

### Requirement: 可变 JSON 更新拒绝过期与并发覆盖

可变权威 JSON SHALL 使用与数据格式版本分离的写入 token。更新 SHALL 在 owner 锁和作用域有效的 writer lease 内核对请求 token、当前内存与磁盘身份，再生成候选值。合作进程 SHALL 共用排他协议；升级、移除、恢复与正常写入 SHALL 互斥。

#### Scenario: 两个编辑基于同一快照保存

- **WHEN** 两个调用基于同一 token 提交不同修改
- **THEN** 最多一个更新 SHALL 成功，另一个 SHALL 返回可识别的冲突并保持已提交内容
- **AND** 系统 SHALL NOT 在锁内无条件接受过期的整文件 replacement

#### Scenario: 外部进程或迟到回调尝试写入

- **WHEN** CLI、Bundle 或旧 Project 代次的回调尝试更新已被占用或替换的存储
- **THEN** 合作进程 SHALL 取得相同 owner 的有效 lease；身份或代次不匹配 SHALL 被拒绝
- **AND** 磁盘摘要与快照不符 SHALL 产生冲突，单实例插件 SHALL NOT 替代存储排他

#### Scenario: 恢复旧备份后提交旧编辑

- **WHEN** 备份恢复或迁移完成后收到操作前的编辑 token
- **THEN** owner SHALL 已分配新的快照身份并拒绝旧编辑
- **AND** 系统 SHALL NOT 因数值计数回到旧值而接受过期请求

### Requirement: JSON 持久成功先于内存发布

可变权威 JSON 的候选值 SHALL 在副本上修改并完整校验，经同目录唯一临时文件、文件同步、原子替换与父目录同步后才发布内存和成功结果。系统 SHALL 区分已知未提交和提交结果未确定；提交结果未确定时 SHALL 暂停该 owner 的后续写入并核验磁盘，不能按未写入盲目重试。

#### Scenario: 完整保存并回读

- **WHEN** 合法修改完成所有持久化步骤
- **THEN** owner SHALL 发布与磁盘一致的新快照并返回新 token
- **AND** 重启 SHALL 读取该快照；通知失败 SHALL NOT 撤销磁盘提交

#### Scenario: 替换前写入失败

- **WHEN** 编码、写入、文件同步或替换之前发生错误
- **THEN** 系统 SHALL 返回已知未提交，保留原磁盘与内存快照
- **AND** 临时文件清理 SHALL 只针对本次操作拥有的文件

#### Scenario: 替换后持久结果不确定

- **WHEN** 目标已被替换但目录同步失败或结果无法确认
- **THEN** 系统 SHALL 返回提交结果未确定并阻止该 owner 后续写入
- **AND** 恢复 SHALL 比对原值与候选身份并完成核验，不得宣称磁盘一定未变

#### Scenario: 进程在磁盘提交后退出

- **WHEN** 数据已持久而进程尚未更新内存或通知便退出
- **THEN** 重启 SHALL 从已验证的磁盘恢复当前值
- **AND** 系统 SHALL NOT 通过旧 UI 快照覆盖新数据，也不得随意采用遗留临时文件

### Requirement: 按材料身份发布和恢复文件

可重建缓存 SHALL 取自登记来源；权威配置、不可变材料、追加诊断与库外引导回执按自身写入协议保存。追加记录 SHALL 保持序号和格式，报告截断位置或不完整记录。业务请求的恢复由原领域负责。

#### Scenario: 缓存或权威文件损坏

- **WHEN** 加载发现缓存或权威配置损坏
- **THEN** 只有登记的可重建缓存 MAY 从实际来源重建；权威原件 SHALL 保留并报告失败
- **AND** 安全进程默认值 SHALL NOT 被保存覆盖损坏文件

#### Scenario: 不可变材料或追加记录不完整

- **WHEN** 发布同身份材料发现不同摘要，或读取追加记录发现截断
- **THEN** 系统 SHALL 拒绝覆盖不可变材料并准确标识不完整记录
- **AND** 系统 SHALL NOT 通过 envelope 重写签名内容，亦不得把诊断 JSONL 当业务恢复事实

#### Scenario: 引导回执位于被替换库之外

- **WHEN** 应用或 Project 数据库/集合的升级尚未完成
- **THEN** Host SHALL 在读取业务库或创建默认值之前，通过集合外的有版本回执与激活身份判定可用目标
- **AND** 最小引导 JSON SHALL 使用已有排他与持久发布原语，不保存第二份业务事实
