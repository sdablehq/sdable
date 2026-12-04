## MODIFIED Requirements

### Requirement: 应用启动阶段由同一权威协调

Host SHALL 由本次启动操作依实际结果推进 Bootstrapping、Preparing、Activating、Running。引导建立最小窗口、诊断、任务监督与维护能力；准备完成必要的数据与受限恢复发现，激活消费已核验事实。仅必要激活与退出准入均允许时开放业务。保留失败阶段、诊断与未确认的写入限制。

#### Scenario: 应用成功启动后进入 Projects

- **WHEN** Human 启动应用，应用数据准备及必要业务激活成功
- **THEN** Host SHALL 按实际完成顺序进入 Running 并开放适用的应用业务，呈现现有 Projects 入口
- **AND** 未打开的项目 SHALL 保持未激活，系统 SHALL NOT 自动恢复上次 Board 或要求逐个项目升级后才能进入 Projects

#### Scenario: 应用准备或激活失败

- **WHEN** 应用关键数据准备或必要业务 owner 激活失败
- **THEN** Host SHALL 保留失败阶段、原诊断和已有维护事实，继续提供最小窗口壳、诊断、恢复与退出
- **AND** 全局业务和业务后台任务 SHALL 保持未开放，部分创建的 owner SHALL 按实际所有权收束，不能发布部分可用状态

#### Scenario: 非关键能力启动失败

- **WHEN** 应用必要激活已成功，而某个非关键 Agent 探测、Preview 或其他可选运行能力未就绪
- **THEN** 系统 SHALL 按既有能力边界报告该能力的具体限制
- **AND** SHALL NOT 将此限制扩大为健康 Project 读取不可用，也不得将缺失能力伪装成已就绪

#### Scenario: 启动遇到尚未打开的受支持旧项目

- **WHEN** 应用启动发现已登记项目仍为受支持旧格式，且本次应用启动无需转换该项目
- **THEN** Preparing SHALL 使用该来源适用的受限维护观察建立必要恢复限制，不打开该项目的当前业务读取器
- **AND** 旧格式本身 SHALL 不产生“Git 操作未完成”失败；应用必要准备成功后进入 Projects，该项目保持未激活且数据版本不因观察改变

#### Scenario: 应用激活消费已核验的准备结果

- **WHEN** 本次启动所需恢复发现及应用数据准备已经完成，Host 开始建立应用业务 owner
- **THEN** 应用激活 SHALL 使用该次准备的有效结果，不重新发起独立的旧项目扫描
- **AND** 结果失效或必要依赖尚未满足时 SHALL 返回原准备边界核验，不能凭业务对象已构造而放行相关效果

#### Scenario: 恢复发现失败保留真实影响范围

- **WHEN** 某已登记项目的恢复来源损坏、不可达或无法证明历史仓库归属
- **THEN** Host SHALL 保留项目、失败阶段、原诊断和未确认的写入限制，提供既有恢复入口
- **AND** Projects 与可证明无依赖的读取 SHALL 保持可用；实际依赖该事实的应用关键维护 SHALL 停在 Preparing，可能冲突的 Git 写入 SHALL 不被当成已允许

#### Scenario: 启动已验证的会话 Agent

- **WHEN** 应用开放业务，Conversational Agent 已通过配置测试且有可用执行入口
- **THEN** Host SHALL 在本次启动委托既有连接 owner 尝试一次真实连接；采用启动发现的 Agent 同时读取模型目录。Cursor 模型列表与档位由实际使用触发。未验证配置不触发，不因栏目挂载重复连接，也不创建 Session、发送 Turn、登录、安装或预探测环境。失败保留实际诊断和显式重试入口。