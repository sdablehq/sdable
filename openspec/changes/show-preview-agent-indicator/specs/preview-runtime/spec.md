## ADDED Requirements

### Requirement: 原生 Preview 标识投影有效 Agent 连接

Host SHALL 仅在 Agent 与具体原生 Preview 成功绑定、首张窗口观察成功且标识 helper 可用后，在该观察确认的精确窗口右上角投影一个独立原生 icon。标识 SHALL 由现有 Preview 控制会话、租约和 NativeSessions 派生；控制连接继续固定到 Attempt Service 及其进程代次，不因所观察的临时窗口变化创建新连接，不新增持久状态或界面连接生命周期；连接有效期间 SHALL 包括观察与等待阶段，不得按单次输入开始和结束闪现。标识 SHALL 使用外部原生窗口实现，不修改目标项目源码、标题栏按钮或 Cua 原生工具协议及权限范围。Popover 第一行 SHALL 显示实际 SDable icon 和“Agent 正在操作”，第二行 SHALL 显示“change: ”及 Host 在连接时从当前绑定 Change.title 派生的真实名称快照，不接受 Agent 提供的名称或猜测值；本能力不承诺连接期间实时推送改名。

#### Scenario: 首次成功观察后显示标识
- **WHEN** Agent 连接一个原生 Preview，Host 确认控制权、窗口身份和首张截图，且 helper 已成功建立投影
- **THEN** 该窗口右上角 SHALL 显示单个 icon，后续输入 SHALL 继续经过既有控制边界
- **AND** 未连接、连接被拒绝、窗口或截图未确认时 SHALL 不显示标识；失败连接 SHALL 保持断开

#### Scenario: 观察与等待保持连接投影
- **WHEN** 有效连接中的 Agent 继续观察或等待，当前没有输入调用
- **THEN** 可见目标窗口上的标识 SHALL 持续存在，Popover SHALL 保持规定的两行内容及 Host 派生名称
- **AND** 标识及 Popover SHALL 不建立、续租或修改任何 Preview 控制权或 Change 生命周期

#### Scenario: 连接结束或驱动失效移除标识
- **WHEN** 显式 disconnect、Turn 结束、租约撤销、运行基础变化、受管进程代次失效，或 Cua driver / channel 失败导致连接不再有效
- **THEN** 标识及 Popover SHALL 在观测到失效时移除，所属 helper SHALL 结束，后续控制 SHALL 按既有边界被拒绝
- **AND** 恢复 SHALL 要求新的有效连接与成功观察，不自动重放输入或恢复旧标识

#### Scenario: 原生窗口可见性决定显示
- **WHEN** 原生投影观测到有效连接的目标窗口被隐藏、最小化、遮挡或移出当前可见桌面
- **THEN** 标识及 Popover SHALL 隐藏，避免继续覆盖已观测到的其他应用或窗口；可见性未知时 SHALL 不显示，隐藏投影 SHALL 不释放仍有效的控制租约
- **AND** helper SHALL 保持普通窗口层级；更高层级窗口 SHALL 由 WindowServer 实际合成遮挡，不以透明系统 overlay 的包围矩形推断实体遮挡；同层或层级未知的前方窗口 SHALL 继续保守隐藏投影
- **AND** 重新观测到窗口可见且连接仍有效时 SHALL 恢复标识；窗口身份无法确认时 SHALL 保持隐藏。系统 SHALL 明示跨进程可见性采样与绘制非原子的边界，不声称零延迟或逐帧同步

#### Scenario: 精确窗口移动与观察目标变化
- **WHEN** 已确认窗口移动、缩放、切换屏幕或全屏，或后续有效观察确认同一受管实例中的另一窗口
- **THEN** 标识 SHALL 依据真实窗口几何和最近确认的窗口身份跟随，不从标题相似、前台顺序或其他实例推测目标
- **AND** 多个 Preview 连接的标识与 Change 名称 SHALL 分别归属各自窗口；旧目标上 SHALL 不保留错误标识

#### Scenario: 观察窗口消失后重新观察
- **WHEN** 有效连接中最近观察的临时对话框或其他窗口消失，但绑定的 Attempt Service、进程代次、租约和控制通道仍有效
- **THEN** helper SHALL 保持存活并隐藏标识及 Popover；后续真实成功观察确认同一受管实例的主窗口或另一个窗口后 SHALL 更新投影并按可见性恢复，不额外要求重新连接
- **AND** 新窗口或复用的窗口编号 SHALL 不自动继承旧观察的标识；未重新确认窗口前 SHALL 保持隐藏，原生输入仍 SHALL 遵守 Cua 原有校验，不新增输入协议或第二控制状态

#### Scenario: 标识 helper 失败时明确拒绝控制
- **WHEN** helper 无法启动、初始化失败或在有效连接期间死亡
- **THEN** 该连接的投影 SHALL 终止；Host SHALL 在后续调用的有效性检查中拒绝控制并返回明确诊断，SHALL NOT 在缺少所需标识能力时继续后续控制
- **AND** 重试 SHALL 经重新连接和成功观察恢复；旧连接的延迟结果 SHALL 不得恢复标识或影响新的连接。失效会话槽位和控制租约 SHALL 继续由既有调用或 Turn 清理路径回收，不引入额外租约生命周期

#### Scenario: 标识保持非侵入与原生工具边界
- **WHEN** Human 查看或打开标识，或 Agent 继续通过原生 Cua 工具观察与操作
- **THEN** 目标项目源码和原有标题栏按钮 SHALL 保持原样，标识 SHALL 只由 Host 供应的独立 helper 呈现；helper 启动、显示及详情交互 SHALL 不抢占当前前台应用或目标窗口的键盘焦点
- **AND** 原生工具名、参数、结果和既有目标授权 SHALL 保持原协议；Agent SHALL 无需填写 Change 名称、额外状态或标识生命周期参数
