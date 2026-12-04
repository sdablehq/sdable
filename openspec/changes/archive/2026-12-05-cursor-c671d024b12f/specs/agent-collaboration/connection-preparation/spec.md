## MODIFIED Requirements

### Requirement: 预会话能力发现不建立 Conversation Session

系统 SHALL 在当前进程按 Agent、认证身份和连接配置持有能力目录。需要 ACP 会话发现能力的 Agent 使用临时 discovery session，完成后关闭；Cursor 的 Composer 草稿可在选定模型时准备原生会话，并将其用于首发。首条 Human 消息接纳时才创建正式 Sdable Session 与 Turn。普通临时发现不发送 Prompt、不进入 Chat Rail、不写 Provider transcript。正式派发按当前会话配置确认选择。

#### Scenario: Human 在首条消息前选择 Claude Code 模型

- **WHEN** Human 为尚未建立 Session 的 Draft 选择 Claude Code
- **THEN** Host SHALL 通过临时 ACP discovery session 读取模型、推理强度和速度 config options
- **AND** discovery SHALL 在返回目录后通过 `session/close` 关闭且 SHALL NOT 调用 `session/delete`、写入 Sdable SessionStore、写入 Provider 持久化 transcript 或发送 Prompt
- **AND** Human SHALL 能在发送首条消息前从该目录选择能力

#### Scenario: 正式 Session 的能力目录已经变化

- **WHEN** 首条消息建立正式 Provider Session，且其 config options 不再包含 Draft 中选择的模型或能力值
- **THEN** Host SHALL 在发送 Prompt 前拒绝该不再有效的选择并保留可重试 Draft
- **AND** SHALL NOT 静默改用另一模型、推理强度或速度

#### Scenario: Composer 草稿复用已准备的 Cursor 会话
- **WHEN** Human 在 Composer 为草稿选定 Cursor 模型
- **THEN** Host SHALL 为该草稿准备原生会话并读取所选模型档位；同一草稿改选 Cursor 模型时复用会话。首发接纳后，同一原生会话 SHALL 交给正式对话并用于发送。
- **AND** 放弃草稿、切换 Agent 或关闭项目时，Host SHALL 收束该草稿尚持有的连接。

#### Scenario: Settings 读取 Cursor 档位后释放资源
- **WHEN** Human 在 Settings 的 Agent 意图中选定 Cursor 模型
- **THEN** Host SHALL 在临时会话读取该模型的档位，读取结束即关闭并回收该连接。Settings 以返回的选项完成选择并保存偏好；其后该意图的真实发送使用正式会话确认和应用已保存的值。

#### Scenario: 应用退出时收束 Cursor 档位选择所用连接
- **WHEN** 在 Composer 或 Settings 档位加载中或加载完成后正常退出 App
- **THEN** Host SHALL 从进程创建时起跟踪对应资源，包括尚待 session/new 响应的连接；退出时由当前持有方完成原生会话的协商关闭以及连接和进程回收，App 完成正常退出。

### Requirement: 模型目录由 Host 在应用运行期发现

每次 App 进程启动时，Host SHALL 为已验证且采用启动发现的 Conversational Agent 独立发现模型目录，仅在进程内保存。失败不能回退旧磁盘目录。按 Agent 和输入代次去重、失效并拒绝迟到观察；页面挂载不触发发现。Cursor 在用户选择 Cursor 并打开模型菜单时按需取得模型列表，选定具体模型后读取其档位；已有有效列表在进程内复用。按已保存的意图直接执行时由真实会话读取并确认所选配置。

#### Scenario: 重启自动发现新增模型

- **WHEN** App 进程启动且已有通过配置测试且采用启动发现的 Agent
- **THEN** 系统 SHALL 对通过配置测试的 Agent 后台读取上游当前可见模型；未验证者等测试通过再发现，不阻塞 App 外壳。

#### Scenario: 目录失败在使用位置恢复

- **WHEN** 目录发现失败或返回空目录
- **THEN** 系统 SHALL 本进程保存发现失败，拒绝依赖目录的新执行，保留原配置测试和连接事实；显式重试走原发现路径。

#### Scenario: 配置变更淘汰过期探测

- **WHEN** Runtime、认证选择或凭据变化，或重新执行配置测试
- **THEN** Host SHALL 清空旧运行期目录并使进行中的旧发现结果失效
- **AND** 新配置通过验证后 SHALL 按该 Agent 的启动或按需触发方式取得新目录，旧请求迟到的成功或失败 SHALL 不覆盖新结果
- **AND** 已保存路由模型与参数 SHALL 保留，执行时 SHALL 根据当前目录拒绝不再支持的选择，不得自动替换

#### Scenario: 启动初始化具有可见阶段和失败终态

- **WHEN** App 启动并为已通过配置测试的 Agent 发现当前目录
- **THEN** Host SHALL 按 Agent 投影初始化中，并在本轮完成后投影就绪或初始化失败
- **AND** 超时、执行失败或空目录 SHALL 结束本轮等待，失败 SHALL 保持到已有合法触发或 Human 显式重新初始化
- **AND** 单 Agent 的失败 SHALL NOT 阻止其他就绪 Agent 的正常使用，目录就绪 SHALL NOT 推断连接就绪

#### Scenario: 模型目录查询允许三十秒

- **WHEN** Host 执行模型目录查询
- **THEN** 完整一轮 Provider 模型发现执行期限 SHALL 为 30 秒，各协议步骤 SHALL 共享绝对 deadline，6 秒后仍未完成的查询 SHALL 能继续等待并接受期限内成功
- **AND** 到期 SHALL 以所属查询超时失败结束，SHALL NOT 被描述为已证实的结果接收或回收失败
- **AND** 真实认证等操作 SHALL 继续使用各自期限，不追加程序版本预检，App 外壳 SHALL 保持可用；进程清理 SHALL 继续使用既有独立有界预算，SHALL NOT 通过丢弃工作线程推断资源已停止

#### Scenario: 重新初始化恢复当前 Agent

- **WHEN** Human 在初始化失败的 Agent 使用位置执行重新初始化
- **THEN** Host SHALL 通过该 Agent 原有的运行期目录入口进入新一轮初始化中并在完成后投影就绪或失败
- **AND** 同 Agent 的在途请求 SHALL 去重，配置变更淘汰的旧成功或旧失败 SHALL NOT 覆盖当前事实
- **AND** 重试 SHALL NOT 更改配置测试、已有连接、Session 绑定或重放业务执行，未验证配置 SHALL NOT 借此绕过配置测试

#### Scenario: 连接完成保留同一输入的就绪目录

- **WHEN** 本轮模型目录已经就绪，随后连接准备完成，且实际 Runtime、Node 执行基础与认证输入仍与目录依据一致
- **THEN** Host SHALL 保留该就绪目录，SHALL NOT 仅因连接完成再次发现并短暂阻断发送
- **AND** 发现尚在进行时，相同输入的触发 SHALL 复用本轮发现；实际输入改变时 SHALL 按原有失效规则重新发现

#### Scenario: 初始化期间各发送入口一致反馈

- **WHEN** 当前 Agent 正在初始化或本轮初始化失败，Human 使用普通发送、回车发送或方案的发送修改入口
- **THEN** 系统 SHALL 各真实提交入口在初始化中或失败时分别按资格拒绝，Host 仍复核；方案保存、确认的独立资格不被取代。