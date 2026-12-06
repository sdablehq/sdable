# agent-collaboration/connection-preparation Specification

## Purpose

规定 Agent 运行输入、组件、认证、配置测试和模型目录从准备到失效的责任。 本能力按来源身份界定实际操作、拒绝条件与可恢复的结果，供后续会话和各业务 owner 核对。

## Requirements

### Requirement: Agent 目录与安装产物由 manifest 驱动且可校验

系统 SHALL 从既有 Agent 目录获取可安装 Agent 的 manifest，并据此解析来源、版本与启动方式。系统 SHALL 保留可在离线状态下解析的本地目录快照，且 SHALL NOT 用宿主包名或版本代替目录来源。Host SHALL 只接受该内置 Agent 已支持的包身份。

安装提交 SHALL 使用既有制品记录保存身份和入口，正常连接与状态读取 SHALL 复用该记录，不重复身份或完整性探测。诊断失败 SHALL NOT 持久化为执行或维护门禁，外部材料变化 SHALL 由实际读取和运行暴露。原安装、升级、交付验证与原子发布保留。

#### Scenario: 从目录安装 Agent

- **WHEN** Human 选择目录中的一个 Agent 进行安装
- **THEN** 系统 SHALL 按 manifest 解析来源与版本，并在安装后校验产物身份
- **AND** 受管 Codex 与 Claude Code SHALL 直接使用目录登记的上游 ACP 原包。Codex SHALL 仅认可 `@agentclientprotocol/codex-acp`，其精确版本与完整性由目录提供。

#### Scenario: 安装使用所选 Node 运行时自带的 npm

- **WHEN** 系统安装或修复受管连接组件
- **THEN** 系统 SHALL 使用所选 Node 运行时内、与该运行时同目录的 npm，并 SHALL NOT 从登录 shell 另找一份 npm
- **AND** 该运行时没有随附 npm 时 SHALL 失败关闭并说明原因，SHALL NOT 静默改用其他 npm

#### Scenario: 安装产物损坏或版本不符

- **WHEN** 安装或升级的真实交付验证发现产物版本或摘要与 manifest 不一致
- **THEN** 系统 SHALL 拒绝发布并保留原安装；普通连接的实际错误 SHALL 由其所属操作报告，不记录诊断准入状态
- **AND** 正常连接 SHALL NOT 为寻找这种外部变化重新遍历或哈希安装材料

#### Scenario: 目录中的 Agent 已下架

- **WHEN** 目录快照不再包含已安装的 Agent
- **THEN** 系统 SHALL 保留下架安装记录并返回目录缺失状态。

#### Scenario: 目录之外的 Agent

- **WHEN** Human 显式提供目录之外的 Agent 启动方式
- **THEN** 系统 SHALL 支持该自定义接入，并同样要求协议协商成功

### Requirement: 认证由 ACP 协商并交由 Agent 完成

认证方式 SHALL 来自该 Agent 的 ACP 声明，登录经其原生认证方式。Host 不读 Agent 私有凭据。

#### Scenario: Agent 声明多种认证方式

- **WHEN** 初始化返回多个认证方式
- **THEN** 系统 SHALL 返回真实声明的认证选项，按所选方式发起登录。

#### Scenario: 需要交互式登录

- **WHEN** Agent 声明的认证方式需要在终端交互完成
- **THEN** 系统 SHALL 以 Agent 提供的方式启动登录，并在完成后重新核对认证状态

#### Scenario: 未认证

- **WHEN** 认证未完成
- **THEN** 系统 SHALL 明确未认证只阻止依赖该 Agent 的操作并保留具体原因，Project 和 App 继续可用。

### Requirement: 连接事实按层保持显式

准备 owner SHALL 分开提供必需运行输入、安装、认证、存活连接和实际协商能力。

#### Scenario: 已安装未认证

- **WHEN** 安装有效但认证未完成
- **THEN** 系统 SHALL 安装有效但未认证时返回待登录，不报告已连接。

#### Scenario: 已认证未连接

- **WHEN** 安装与认证有效但当前没有存活连接
- **THEN** 系统 SHALL 安装及认证有效但无存活连接，可显式连接。

#### Scenario: 连接存活

- **WHEN** 初始化成功且连接仍存活
- **THEN** 系统 SHALL 成功初始化且存活才发布已连接，按协商能力准入。

#### Scenario: 可用终态被各表面一致投影

- **WHEN** 连接成立、所需能力已协商，且安装产物既未缺失也未被判为不可信
- **THEN** 系统 SHALL 受信安装、有效连接与所需能力齐备时允许输入。

### Requirement: 本机运行时可执行决定 Agent 可用性与可选项

Host SHALL 原样执行 Custom 的 program、args、env，并保持其与发现记录独立。Provider CLI 的显式发现使用登录 shell；已确认入口及所需 MCP Node 可直接使用。

#### Scenario: 尚未取得本机事实

- **WHEN** 界面已打开而该 Agent 的环境记录尚在读取或读取后不存在
- **THEN** 系统 SHALL 提供支持范围和未读取/无记录的区别，安装完成仅更新安装事实。

#### Scenario: 空配置或旧配置没有当前 Agent 的选择

- **WHEN** 新配置的选择映射为空，或旧配置只保存其他 Agent 的选择，且当前定义仍声明该 Agent 的选项
- **THEN** 系统 SHALL 按当前定义派生无显式选择的首项，读取和保存不补写选择、影响其他选项或常用列表，此派生不证明认证或连接。

#### Scenario: 显式运行时选择不再受支持

- **WHEN** 持久配置为内置或自定义 Agent 显式保存了当前定义不再声明的运行时选择
- **THEN** Host SHALL 在启动 Agent 前返回该选择无效的诊断，且 SHALL NOT 借用另一个选项的可执行文件建立连接

#### Scenario: 上一次观测在重启后立即可用

- **WHEN** 重启后读取到已发现入口或已有显式配置
- **THEN** 系统 SHALL 直接使用该输入，不后台重新观测或按年龄过期
- **AND** 该记录 SHALL NOT 证明 live connection 或 Turn 资格；连接仍须实际 ACP 初始化和原有业务准入

#### Scenario: 只有一个运行时选项存在

- **WHEN** Settings 显式检测确认 Agent 多个运行时选项中只存在一个
- **THEN** 系统 SHALL 保存找到的入口，未找到项返回本次正常缺失结果，不建立失败历史或阻断已有配置

#### Scenario: 没有任何运行时选项存在

- **WHEN** Settings 显式检测未找到该 Agent 的任何入口，且没有配置或已保存的实际入口
- **THEN** 系统 SHALL 告知缺失来源并提供该来源复测入口，仅在有适用官方安装入口时展示指南；缺失属于正常观测，SHALL NOT 生成探测失败报告或启动依赖该入口的安装、登录、连接。

#### Scenario: Node 运行时不足以运行 Agent

- **WHEN** Node 入口已提供，但展示版本缺失或较旧
- **THEN** 系统 SHALL 使用已有 Node 直接执行，不将缺展示版本或旧版本单列门禁。native 与 Custom 本体不依赖无关 Node。

#### Scenario: 所选运行时失效但其他来源可用

- **WHEN** Human 所选来源不可用或已不受支持，但同一 Agent 的其他来源探测可用
- **THEN** 系统 SHALL 只报告选定来源失效，显式切换仍守活动 Turn 的选择锁。

#### Scenario: Node 探测失败不误报为版本不足

- **WHEN** Settings 显式 Node 探测在准备输出、启动、等待、读取、退出或解析阶段失败，或在既有期限内未完成
- **THEN** 系统 SHALL 显式 Node 探测失败保留阶段、输出、期限及原因，不推断版本低或失效既有配置。

#### Scenario: 修复探测条件后显式重试

- **WHEN** Human 修复外部探测条件后通过 Settings 检测入口显式重试
- **THEN** 系统 SHALL 返回本次发现结果，不以诊断恢复执行资格
- **AND** 成功重试 SHALL NOT 自动重放此前失败的消息

#### Scenario: 正常缺失与探测器失败分别结算

- **WHEN** 所属来源成功查明没有可执行入口，或检查因超时、解析失败等未取得结论
- **THEN** Host SHALL 将前者发布为未找到，将后者按原身份发布为检测失败。二者均可单项复测；已有配置或已保存入口保持可管理。

### Requirement: 唯一下一步动作由分层事实推导

连接准备 SHALL 按真实需要的程序、安装、认证与连接派生一个下一步，组件升级独立依据候选目录。

#### Scenario: 无可用运行时时不提供登录

- **WHEN** 本机运行时可执行缺失
- **THEN** 系统 SHALL 缺少所需程序时不因认证未知而要求先登录。

#### Scenario: 安装层未就绪时不提供连接

- **WHEN** 连接组件未安装或需要修复
- **THEN** 系统 SHALL 所需安装缺失或应修复时返回相应安装或修复。

#### Scenario: 连接组件存在更新版本

- **WHEN** 已安装且通过校验的连接组件在目录中有更新的版本
- **THEN** 系统 SHALL 受信安装存在更新时仍可连接和输入。

#### Scenario: 受管连接器连接失败时可达更新

- **WHEN** 受管连接组件的连接尝试失败，而本机 Agent 可能已经前进到更新的 ACP 版本
- **THEN** 系统 SHALL 保留连接重试与显式探测。先获取目录，再据更高版本独立升级；无更新或探测失败不安装。

### Requirement: 外部环境变化被准确探测并提供最小修复

显式发现 SHALL 按来源解析。Codex App 使用所选 App 的入口声明，不固定内部目录，不跟随链接接受包外目标。正常连接复用已绑定入口；真实失败保留原选择，可显式重试。

#### Scenario: 外部 Agent 更新或移动

- **WHEN** 外部 Agent 自身更新或移动导致原确认路径不可用
- **THEN** 系统 SHALL 程序移动后报告旧路径实际失败，显式重新发现成功才保存新入口，不重放请求。

#### Scenario: 核对失败

- **WHEN** Settings 显式检测失败，或使用配置或已发现入口的实际连接失败
- **THEN** 系统 SHALL 保留检测或连接阶段的实际错误，不按字符串将 ACP 或启动失败改成缺程序、低版本或安装不可信。

#### Scenario: 连接中断

- **WHEN** 已建立的连接中断或进程退出
- **THEN** 系统 SHALL 断连或进程退出时发布中断原因，允许明确重试。

#### Scenario: Codex App 声明入口由显式检测确认

- **WHEN** Human 在 Settings 检测 codex-app，系统应用登记、受支持包声明和唯一入口可用
- **THEN** Host SHALL 保存该入口和实际身份探测结果，后续连接直接消费它
- **AND** 应用或包目录移动后的重新发现 SHALL 只在下一次显式检测执行，不要求用户填写内部路径

#### Scenario: 显式发现的来源无效或有歧义

- **WHEN** Settings 检测发现包声明缺失、损坏、多候选、布局不支持、路径为空或越界，或目标不可执行
- **THEN** owner SHALL 返回该来源当次具体失败，不持久失败、不回退其他程序或发布成功元数据
- **AND** 修复后显式检测 SHALL 可恢复该来源；旧结果不能覆盖较新的选择或检查

### Requirement: 所有权边界与迁移保持显式

Host SHALL 只持有 Sdable 连接、安装与认证方式的记录，并停用已被替代机制的读取、写入和执行入口。Agent 原生配置、模型、工具及凭据由原运行时持有。

#### Scenario: Agent 原生配置

- **WHEN** 外部 Agent 使用自身配置、凭据或原生 MCP
- **THEN** 系统 SHALL 保留 Agent 原生配置的独立性。

#### Scenario: 无法安全迁移的旧状态

- **WHEN** 旧连接状态无法被安全迁移
- **THEN** 系统 SHALL 旧状态无法安全识别时返回需显式重新接入，不宣称已配置或已连接。

### Requirement: 检查按事实依赖失效并限定执行范围

系统 SHALL 复用配置及必要的已发现入口，将安装、认证、连接、模型各归原 owner。SHALL NOT 保留机器观测缓存、配置摘要确认历史或 failure 表。配置选择按原业务规则更新对应准备与模型；连接通过真实 ACP 初始化，不以成功环境诊断授予权限。

Host SHALL 让同一 Agent、同一有效运行输入的并发准备请求共享同一次准备及其结果。已有连接仍存活且运行输入未变时，后续发送 SHALL 复用该连接的有效准备事实，不因发送本身重跑完整 Node 与 OpenSpec 探测。新连接 SHALL 直接消费可用执行输入和安装记录，不启动版本、路径发现或材料完整性预探测；环境确认 SHALL NOT 单独授予连接成功或 Turn 准入。准备事实 SHALL 随其依赖输入或连接实例失效，旧请求的结果 SHALL NOT 发布为新输入的事实。

#### Scenario: 切换认证或更新凭据

- **WHEN** Human 切换账户与 API Key、完成登录或更新当前使用的凭据
- **THEN** 系统 SHALL 失效对应 Agent 的连接与模型结果，保留 Node 与本机程序观测；SHALL NOT 因此启动全机检查
- **AND** 再次选择已选认证方式 SHALL NOT 产生失效副作用

#### Scenario: 安装组件或连接尝试结束

- **WHEN** 连接组件安装完成，或连接尝试成功或失败
- **THEN** 系统 SHALL 更新该步骤负责的事实，保留本机程序观测；SHALL NOT 从头重跑所有检查
- **AND** 失败 SHALL 保留诊断与显式重试入口，SHALL NOT 将保留的机器观测当作连接成功

#### Scenario: 运行时输入变化

- **WHEN** Human 改选 Agent 运行时选项或修改自定义程序、影响启动的参数与环境
- **THEN** 系统 SHALL 按原规则失效该 Agent 的配置测试、连接准备与模型结果；新选择已有实际执行输入时 SHALL 可复用，否则 SHALL 显示未检查
- **AND** Node 选择或已确认执行基础改变时 SHALL 只影响依赖它的事实，保留其他选项和无关程序结果
- **AND** 该变化 SHALL NOT 自动扫描全机；旧后台或准备结果 SHALL NOT 覆盖新输入

#### Scenario: 一次机器观测只扫描一次目录

- **WHEN** Human 在 Settings 明确检测所选 Agent 或一批环境依赖
- **THEN** Host SHALL 复用来源发现，在请求范围内一次批量解析并执行必要身份探测，不为每个选项重复扫描全目录
- **AND** 仅首次进入 Agent 连接设置可按支持连接且具备内置发现方式的来源发起一次汇总探测；普通页面重读、再次进入、应用重启、观测年龄及连接重建 SHALL NOT 触发这一流程

#### Scenario: 并发准备共享成功或失败

- **WHEN** 同一 Agent 的多个合法请求在相同有效运行输入下并发准备连接
- **THEN** Host SHALL 只执行本轮必要准备一次，并让等待者取得同一成功事实或同一来源失败
- **AND** 本轮失败 SHALL NOT 使其他等待者自动开始下一轮；后续显式请求 SHALL 能按已有规则重新准备
- **AND** 各业务请求仍 SHALL 独立执行原有准入，准备共享 SHALL NOT 合并消息、自动发送或推断 Turn 成功

#### Scenario: 复用存活连接不重复完整环境探测

- **WHEN** 已准备的连接仍存活且运行输入未变，Human 再次发送消息
- **THEN** Host SHALL 复用有效准备事实并继续本次执行的即时准入，SHALL NOT 仅因发送重跑完整 Node 与 OpenSpec 探测
- **AND** 连接中断后新的连接 SHALL 重新进行 ACP 初始化，保留仍可用执行输入；输入改变 SHALL 按局部失效规则处理，不夹带环境复检

#### Scenario: 旧准备晚到不能恢复失效事实

- **WHEN** 准备尚未完成时其运行输入或所需连接实例已经失效
- **THEN** 该准备的成功或失败 SHALL NOT 覆盖当前输入的准备与连接事实
- **AND** 依赖旧输入的请求 SHALL NOT 将该晚到结果用作发送许可

#### Scenario: 只打开设置并结束探测
- **WHEN** 冷启动后未发送消息，账户、模型或能力探测完成、失败、超时或取消
- **THEN** 其 owner SHALL 在既有期限内收束自己的临时进程与连接并释放借用和制品占用，保留有效范围内的观测。共享的业务连接 SHALL 继续由原 owner 管理。
- **AND** 临时 discovery session 按既有协议正常关闭；若结果触发正式连接恢复，恢复的连接 SHALL 有可识别的实际 owner。

#### Scenario: 清理失败或旧探测晚到
- **WHEN** 收尾未能证明资源释放，或配置改变后收到旧结果
- **THEN** Host SHALL 保留具体操作、资源归属和原诊断；旧结果不得覆盖当前事实，清理失败不得伪报已释放。

#### Scenario: 首次汇总与后续来源复测

- **WHEN** 本机首次进入 Agent 连接设置
- **THEN** Host SHALL 只聚合已支持连接且可由 Host 发现的内置来源，按来源身份调用各自的检测逻辑。每项独立结算，一项失败仍保留其他项；全部缺失也结束首次检测。重复挂载共享同一次请求，退出中断仅恢复未结算项。
- **AND** 以后 SHALL 只由用户触发目标来源检测，保留显式选择；升级新登记来源初始待检测。首次完成记录仅约束调度，SHALL NOT 充当连接准入或失败历史。

### Requirement: 认证准备状态由 Host 统一投影

认证观测 SHALL 按实际 Agent、方式及检查基础归位，当前下一步由当前选择派生。

#### Scenario: 登录成功推进到连接

- **WHEN** 当前账户认证登录完成或刷新确认为已登录
- **THEN** 系统 SHALL 复查已登录仅更新账户认证事实，前置条件满足时可连接。

#### Scenario: 切换认证方式后旧结果到达

- **WHEN** 账户检查返回前 Human 已切换到 API Key
- **THEN** 返回值 SHALL 只更新账户观测，下一步仍 SHALL 依据 API Key 的状态推导

### Requirement: 已连接配置切换先确认影响

改变现有连接绑定的运行时或认证 SHALL 经过明确确认。活动 Turn 拒绝切换，未建立连接可直接选择；重复相同选择不失效。

#### Scenario: 取消已连接配置切换

- **WHEN** Human 点击另一运行时或认证方式后取消确认
- **THEN** 系统 SHALL 取消确认不写配置、不断连、不清空模型。

#### Scenario: 确认已连接配置切换

- **WHEN** Human 确认断开并切换且没有进行中的 Turn
- **THEN** 系统 SHALL 仅在已确认且无活动 Turn 时保存并使相应连接及目录失效，保留凭据与会话。

#### Scenario: 执行期间尝试切换

- **WHEN** 对应 Agent 仍有执行中的 Turn
- **THEN** 系统 SHALL 活动 Turn 内拒绝切换，原选择和连接保持。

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

### Requirement: Agent 对话可用性由连接事实与协商结果决定

Host SHALL 依据实际连接和所需协商能力决定是否可路由 Turn。安装、认证、配置元数据与当前连接按各自来源维护。

#### Scenario: 已具备连接条件但尚未连接

- **WHEN** 安装与认证有效但当前没有存活连接
- **THEN** 系统 SHALL 安装认证就绪但无存活连接时可显式连接，不报告已连接。

#### Scenario: 首次连接没有历史元数据

- **WHEN** Human 显式连接已具备安装条件的 Agent，且没有历史元数据或历史探测未就绪
- **THEN** 系统 SHALL 首次显式连接用实际运行输入初始化，不要求旧元数据或预先探测；成功后再记录元数据、独立发现模型。

#### Scenario: 首次连接失败后重试

- **WHEN** 无历史元数据的连接在 Runtime 解析或协议初始化阶段失败，Human 修复外部条件后重试
- **THEN** 系统 SHALL 解析或协商失败不发布成功元数据；显式重试重新解析并初始化，换运行时淘汰旧目录及迟到结果。

#### Scenario: 连接失败

- **WHEN** 显式连接尝试失败
- **THEN** 系统 SHALL 保留连接条件与诊断，修复后可重试，不切换来源或认证。

#### Scenario: 缺少或损坏的安装产物

- **WHEN** 所需安装产物缺失、摘要不符或安装记录缺失
- **THEN** Host SHALL 拒绝用缺失、摘要不符或无安装记录的产物建立连接，返回具体原因及修复入口。

#### Scenario: 未协商的登录状态

- **WHEN** 连接前读取到的 Agent 登录状态缺失、无效或相互矛盾
- **THEN** 系统 SHALL 未协商的登录观察缺失或矛盾不能证明连接失败或成功，凭据选择仍按原准入。

#### Scenario: 已连接但能力不完整

- **WHEN** 连接成立但协商结果未覆盖所需的会话能力
- **THEN** 系统 SHALL 连接存活但缺少所需能力时拒绝路由并指出缺失能力。

#### Scenario: 连接器升级或重连改变实例可用性
- **WHEN** 目标实例的可路由能力或恢复条件发生变化
- **THEN** Host SHALL 先发布可回读的当前事实，再按实例通知消费者重新评估；调用方 SHALL 能区分暂待恢复和需要处理，同一事实可用于普通重连与维护。设置入口保留具体诊断与操作。

### Requirement: 常用列表仅映射已支持的 Agent

可选集 SHALL 来自 integration definition 的 conversational 支持，当前可写资格还须检查真实连接。

#### Scenario: 常用列表排除未支持项目

- **WHEN** 常用列表收到 conversational、configurationOnly 和缺少 definition 的 Agent
- **THEN** 系统 SHALL 未声明或 configurationOnly 的 Agent 不进入常用可选集合，未连接的受支持 Agent 不可提交为已勾选。

### Requirement: 连接组件维护按 Agent 隔离并先探测更新

组件维护 SHALL 按 Agent 记录动作、进度与结算，更新探测只刷新目录。升级需要独立显式请求。

#### Scenario: 安装中切换 Agent

- **WHEN** Human 安装 A 的连接组件并切换到 B
- **THEN** 系统 SHALL 只向所属 Agent 发布在途维护状态。

#### Scenario: 探测未发现更新或失败

- **WHEN** Human 探测组件更新，目录未提供更高版本或读取失败
- **THEN** 系统 SHALL 无更高版本或探测失败不得安装，保留具体原因供重试。

#### Scenario: 探测确认更新后升级

- **WHEN** Host 比较确认已安装组件有可用更新且 Human 点击升级
- **THEN** 系统 SHALL 明确确认后按安装原子发布与实际超时处理，成功、失败都结算该 Agent 忙状态。

#### Scenario: 共享安装有业务操作在途

- **WHEN** 已确认升级，但目标制品仍有实际业务工作使用
- **THEN** Host SHALL 在本次请求内显示等待原因，让已开始的操作正常结算，限制新的冲突操作插队，其他 Agent 不受影响。占用安全释放后重新核验候选并继续。
- **AND** Human 取消等待、等待超时或 Host 中断 SHALL 结束本次维护，保留旧安装和原业务；后续需要重新显式升级。空闲业务连接仅在既有会话恢复契约成立时正常释放。

#### Scenario: 后台登录检测占用升级目标

- **WHEN** 已确认升级，目标只被后台认证或能力检测占用
- **THEN** 检测 SHALL 在既有期限内结算或受控取消，释放自己持有的资源；仅供检测的空闲连接 SHALL 正常关闭。维护 SHALL 在释放并复核目标后继续，连续刷新不得无限延后维护。
- **AND** 未登录或探测超时 SHALL 仅更新对应认证事实及其诊断；已知版本、身份和完整性满足安装条件时仍可安装。无法安全释放真实占用时 SHALL 显示具体原因并提供显式重试。

#### Scenario: 用户正在交互式登录

- **WHEN** 用户在原生登录窗口操作时确认升级
- **THEN** Host SHALL 仅在登录实际使用目标制品时等待其完成或由用户取消；独立客户端登录允许升级继续。升级 SHALL 保留当前认证选择和凭据，不替用户中断登录。迟到的认证结果只更新仍有效的身份与代次。

#### Scenario: 安装中断或重复读取结果

- **WHEN** 下载、校验或原子提交失败，或响应在提交后丢失
- **THEN** Host SHALL 以最近完整提交的安装记录结算版本。提交前保留旧安装；已提交则读取新安装，恢复时不重放安装或输入。

#### Scenario: 新制品提交成功

- **WHEN** 已确认候选原子替换为不同制品
- **THEN** 设置页 SHALL 显示该 Agent 的新版本，立即通过 Host 发起一次新制品的 ACP 验证并显示验证进度，保留原有会话身份、执行者和认证选择；其他 Agent 的事实不受影响。
- **AND** 仅探测到候选或重读同一提交 SHALL NOT 触发新的失效。

#### Scenario: 远端下载慢时仍可使用旧版
- **WHEN** 已确认候选正在下载或 staging 校验，尚未申请替换
- **THEN** Host SHALL 允许旧安装的正常业务继续；进入独占边界后 SHALL 重新核验目标，仅阻止冲突的新操作并允许旧操作正常结算。

### Requirement: 配置测试与 Live Connection 分别呈现各自事实

配置测试 SHALL 分别记录当前 Runtime、Authentication、必要 connector 与 Provider protocol 的实际结果，整体通过后可展示本次已验证版本。Live Connection 按实际连接结果结算。

#### Scenario: Human 显式测试 Conversational Agent 配置

- **WHEN** Human 在 Settings 对 Conversational Agent 执行 Test configuration
- **THEN** Host SHALL 分别返回各层真实结论和原失败维度，只有整体通过才发布用于展示的已验证版本。

#### Scenario: 部分配置检查通过

- **WHEN** 当前 Configuration Test 的 Runtime、Authentication 或 Protocol 已通过，但所需 Connector 缺失导致整体失败
- **THEN** 系统 SHALL 只更新已测的单项；认证准备与测试结论相互独立，组件缺失或下载状态不能因协议测试改写。

#### Scenario: Settings 将 ACP 交付与初始化投影为同一递进要求

- **WHEN** Conversational Agent 使用原生或受管理 ACP protocol
- **THEN** 系统 SHALL 依 definition 的 native 或 managed 交付类别检查安装和协议初始化，不把安装成功记作已协商。

#### Scenario: 已通过配置尝试协议连接

- **WHEN** Conversational Agent 的当前 Configuration Test 已通过且 Human 执行 Connect
- **THEN** 系统 SHALL 分别发布 disconnected、connecting、connected 或 failed。存活且已初始化才记已连接；失败保留原通过配置和重试资格。

#### Scenario: 配置外部事实在测试后漂移

- **WHEN** 外部 Runtime、账号或材料在 Test 后变化
- **THEN** 普通连接 SHALL 使用配置或已发现入口直接执行，实际认证和协议失败归属真实阶段
- **AND** 系统 SHALL NOT 自动扫描或清空意图选择；后续显式 Test 返回本次真实业务结果

### Requirement: 认证准备与显式探测维护当前 Authentication 事实

连接、登录、认证刷新与模型发现 SHALL NOT 夹带环境预探测。配置路径和Custom输入直接执行，凭据编辑不依赖历史诊断。

#### Scenario: Authentication inventory 与当前选择分离

- **WHEN** Provider 声明一个或多个 Authentication option
- **THEN** Host SHALL 保留每种方式的准备状态并允许选择未完成方式；删除非当前 Secret 不改变选择，删除当前 Secret 时保留选择并标为未完成，不切换到其他方式。

#### Scenario: Human 在首次测试前准备原生认证

- **WHEN** 当前 Runtime option 已选择但尚无 Probe 或 Configuration Test 结果
- **THEN** 系统 SHALL 第一次配置测试前允许沿所选 Runtime 入口登录/管理凭据；缺所需入口返回对应检测要求，不先跑完整测试。

#### Scenario: 原生登录完成后刷新 Authentication inventory

- **WHEN** Human 从 Settings 启动原生登录，且所选 Runtime 随后确认账号已经登录
- **THEN** 系统 SHALL 原生登录完成后从所属 Provider 重新探测并只更新该方式的 inventory，无需完整配置测试。

#### Scenario: Human 主动刷新 Account 认证状态

- **WHEN** Human 已选择 Runtime 与 Account authentication，并请求刷新该账号的认证状态
- **THEN** 系统 SHALL 显式刷新仅执行所选 Runtime 的认证探测，不启动登录、登出、完整测试或 Agent 会话。

#### Scenario: 异步配置操作解析本机程序

- **WHEN** Settings 明确请求发现内置程序
- **THEN** 解析 SHALL 通过既有异步执行 owner 等待，不在异步调度线程嵌套启动运行时
- **AND** 登录 shell 解析 SHALL 保留既有独立期限与带标记输出规则，仅命令不存在可返回缺失，启动、超时和解析失败 SHALL 保留具体原因
- **AND** 下载 Connector、登录和认证刷新 SHALL 消费配置或已发现入口，不先重新扫描程序或探测 Node/npm 版本
- **AND** 失败保留原动作和错误，重试成功仅更新该 owner 的事实。

### Requirement: Agent 选择变更按实际 Runtime contract 失效

不同的 Runtime 或认证选择 SHALL 失效其依赖的连接准备事实。仅实际 Runtime contract 改变才失效依赖该 contract 的意图模型选择。

#### Scenario: Human 选择 Runtime 或 Authentication

- **WHEN** Human 切换到不同的 Runtime option 或 Authentication option
- **THEN** Host SHALL 只保存新选择并使 Configuration Test 回到未测试；不自动测试、连接、探测认证或将旧版本作为当前结果。

#### Scenario: 重复点击当前 Runtime

- **WHEN** Human 点击当前已选择的 Runtime option，或调用相同 Runtime 的 Host 选择命令
- **THEN** 系统 SHALL 保持当前配置、Configuration Test、Catalog 与 Live Connection，不持久化或执行失效操作
- **AND** 只有实际切换 Runtime SHALL 执行既有配置失效规则；失败后的重新测试 SHALL 继续通过独立 Test 动作执行

#### Scenario: Runtime contract 明确改变

- **WHEN** Human 从一个 Runtime option 切换到能力矩阵或执行契约不同的 runtime contract，例如 Cursor CLI 到 Cursor SDK
- **THEN** 系统 SHALL 关闭旧 Live Connection、清除旧 Catalog 并使对应 意图 模型能力选择失效
- **AND** Runtime option 只改变安装来源但保持相同 contract 时 SHALL 保留 意图 选择

#### Scenario: 旧的扁平选择配置仍然存在

- **WHEN** Host 读取仍使用 `customExecutables` 或 `apiKeyAdapters` 的旧 Agent 配置
- **THEN** 系统 SHALL 明确拒绝该旧配置并投影启动诊断
- **AND** SHALL NOT 静默迁移、兼容读取或与新的结构化 Selection 双轨执行

### Requirement: Agent 目录保留可发现能力和协议支持边界

模型发现 SHALL 使用所属 Provider 当前可信目录及协议能力；不补造可选维度或会话资格。

#### Scenario: 缺少可信 Conversation protocol 的 Agent 等待支持

- **WHEN** Provider Definition 尚未声明满足 Sdable 治理边界的可信 Conversation protocol
- **THEN** 系统 SHALL 缺乏可信对话协议证据时不授予对话资格，已有配置能力可独立保留。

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

### Requirement: Node 执行基础变更使 Agent 配置测试失效

Human 改选、显式检测提交新的 Node 执行基础或已知消费契约变化时，Host SHALL 仅使依赖该基础的测试、目录和后续连接准备失效。普通重读和结果年龄不触发失效；正常请求不扫描路径、计算摘要或运行 --version。已执行中的 Turn 继续。

#### Scenario: 已测试后切换 Node

- **WHEN** 已通过配置测试的 Agent 所用 Node 执行基础发生变更
- **THEN** 系统 SHALL 变更后要求依赖此 Node 的 Agent 重新测试。通过后可连接和发现模型；不清空无关 Agent 事实。

### Requirement: Agent 检查保持分层来源

连接、安装、认证和可用性 SHALL 分层提供实际检查状态与原诊断。各 owner 继续拥有自身执行与恢复。

#### Scenario: 部分 Agent 检查通过

- **WHEN** 安装可用但认证或协议连接未满足，或实际读取失败
- **THEN** 系统 SHALL 逐层返回已通过、尚待处理或失败及实际原因，不能因后续未过而覆盖此前单项结果。

### Requirement: Agent 认证需求作为准备事实恢复

Host SHALL 接收明确的 Provider 认证需求或协议认证专用拒绝，并将其关联到原认证方式。普通退出、空目录、超时及不明错误不得被归为未登录。

#### Scenario: 未登录或认证失效

- **WHEN** 已配置 Conversational Agent 在准备或目录发现中明确报告当前认证缺失或失效
- **THEN** Host SHALL 投影当前认证需要处理并阻止依赖该认证的执行，保留 App、Project 与其他 Agent 的可用性
- **AND** 连接状态及下一步 SHALL 与这一新事实一致，不得仅因旧连接存活而掩盖认证需求或宣称对话可用
- **AND** SHALL 提供该 Agent 实际支持的认证或配置路径，不读取其私有凭据文件

#### Scenario: 认证完成后实际恢复

- **WHEN** Human 完成适用认证且 Host 实际复查确认当前认证就绪
- **THEN** Host SHALL 通过既有准备路径实际重新发现所需目录并恢复所需连接，各自结果独立投影
- **AND** SHALL NOT 仅凭登录动作或认证就绪宣称目录或连接就绪，SHALL NOT 自动重放消息、Prompt 或 Turn

#### Scenario: 登录取消或失败

- **WHEN** 登录被取消、未确认或失败
- **THEN** Host SHALL 保留认证未就绪并允许 Human 再次执行适用动作；取消或未确认本身是预期结果，实际登录执行或认证探测失败 SHALL 保留真实诊断并按既有规则报告
- **AND** SHALL NOT 虚构认证成功或触发依赖成功的恢复

#### Scenario: 旧认证或发现结果迟到

- **WHEN** 认证方式、Runtime、凭据或其他发现依据已变化，而旧认证或目录结果随后返回
- **THEN** Host SHALL 只允许结果更新其仍有效的身份与代次，不覆盖当前选择、连接或目录事实

#### Scenario: 不能确认认证需求

- **WHEN** Provider 返回网络、权限、配额、超时、空目录或其他不能明确证明认证需求的结果
- **THEN** Host SHALL 保留原结果的真实失败身份和诊断，不将其改写为未登录

### Requirement: Agent 接口大版本仅在显式接入或刷新时确认

系统 SHALL 在 Human 显式发现接入入口、完成所选运行时接入准备或显式刷新 Agent 信息／模型时，由该 Agent 所属适配器判定其接口大版本，并将实际版本与大版本随同一运行时入口记录保存。一次请求 SHALL 复用已取得的版本观测，不为模型、认证和连接消费者分别运行版本探测。各 Agent SHALL 使用各自的判定规则；没有版本专属接口需求的 Agent SHALL 继续使用现有路径，不要求共同的版本格式或人为划分版本系列。

页面读取、应用重启、后台模型目录重建、普通连接／重连及发送消息 SHALL 消费已保存记录，SHALL NOT 为大版本分流再次执行版本探测。大版本只决定接口选择，SHALL NOT 表示连接、认证或 Turn 准入成立。

#### Scenario: OpenCode 首次显式接入确认版本

- **WHEN** Human 显式发现或接入所选 OpenCode 入口，程序返回可识别的 v1 或 v2 版本
- **THEN** Host SHALL 保存该入口的实际版本及对应大版本，后续接口调用 SHALL 使用该记录
- **AND** 同次接入已获得版本时 SHALL NOT 再运行一次相同探测

#### Scenario: 后续场景与重启复用记录

- **WHEN** 已保存有效大版本且运行时选择未变，页面读取、重启、自动模型发现、连接重建或消息发送发生
- **THEN** Host SHALL 使用该入口已保存的大版本选择实现，版本探测子进程调用次数 SHALL 为零
- **AND** 必要的 ACP 初始化和模型读取 SHALL 按原合约执行

#### Scenario: 显式刷新重新确认大版本

- **WHEN** Human 显式刷新 Agent 信息或模型，外部 OpenCode 已从 v1 升级到 v2
- **THEN** Host SHALL 在本次请求内重新确认并保存 OpenCode v2，失效旧运行时的模型目录与进行中的旧发现结果，并使用该版本路径读取新目录
- **AND** 未显式刷新前 SHALL 继续消费保存的版本；旧接口真实失败 SHALL 保留原因并提示显式刷新，SHALL NOT 在失败后自动重新探测或试跑另一系列

#### Scenario: 未知版本或刷新失败

- **WHEN** OpenCode 没有可识别的已保存版本、报告未支持的大版本，或显式版本刷新失败
- **THEN** 需要版本分流的操作 SHALL 返回具体未知、不支持或探测失败原因，并提供显式刷新入口；SHALL NOT 猜测为 OpenCode v1 或 v2
- **AND** 旧记录 SHALL 保留其原观测含义，失败 SHALL NOT 发布为新的成功记录或阻断独立的真实 ACP 连接尝试

#### Scenario: 并发刷新和运行时切换

- **WHEN** 版本确认尚未完成时运行时输入已改变，或同一输入存在并发刷新
- **THEN** Host SHALL 复用既有请求合并与发布顺序规则；旧输入或已失效请求的版本和模型结果 SHALL NOT 覆盖当前记录
- **AND** 切换到另一入口 SHALL NOT 借用原入口的大版本

### Requirement: Agent 连接设置在所属配置行完成接入与维护

Settings SHALL 按每个 Agent 的已发现入口、实际配置输入及当前来源观测决定呈现内容。访问时机只决定发现请求的触发范围。配置表 SHALL 按当前用户选择呈现可执行操作并从连接 owner 读取实际结果。

#### Scenario: 首次访问不同 Agent 的展示可分别推进
- **WHEN** 同一次首次汇总中，一个 Agent 已有入口，另一个没有入口或仍在检测
- **THEN** 前者 SHALL 按定义展示来源、适用的组件与认证以及连接行；后者 SHALL 仅展示当前来源准备所需内容。支持列表、派生默认选项和首次汇总完成都不构成已配置。

#### Scenario: 后续访问按实际配置基础呈现
- **WHEN** 后续进入设置，仍无实际输入、已有配置、所选来源失效或升级新添来源
- **THEN** 无输入者 SHALL 提供目标来源检测及有依据的安装提示；已配置者 SHALL 可管理原选择并原位修复或切换。新增来源 SHALL 标为待检测；打开 Tab 不发起新的汇总。

#### Scenario: 配置表按四步三列呈现
- **WHEN** 当前 Tab 已有实际配置或发现任一入口
- **THEN** Settings SHALL 依次展示运行时、适用的连接组件、认证方式、连接。左列为项目名，中列为值与编辑控件，右列为行级动作；已连接后整表常驻，常用 Agent 独立置于表外。
- **AND** 组件行 SHALL 显示已安装版本及其维护入口；所需 Node 的准备动作归在该行。连接行 SHALL 显示实际状态及当前可用的连接或重试动作。

#### Scenario: 选择来源与检测分别操作
- **WHEN** 选用 CLI 的用户在同一行点击 App 卡右下角的刷新图标
- **THEN** Settings SHALL 只检测 App，CLI 保持选中并保留当前连接。来源卡 SHALL 等宽，名称在整张卡片内水平、垂直居中；右下角刷新可独立操作，长版本及技术详情在中列下方呈现，窄窗成组换行。显式切换按既有确认与锁定规则执行。

#### Scenario: 认证步骤归入配置表

- **WHEN** Human 在「设置 → Agent 连接」查看待登录的 Claude Code 并切换认证方式
- **THEN** 当前 Tab 的整页 SHALL 仅呈现一个「认证方式」组，位于配置表内。选择账户时唯一登录入口位于账户子行；选择 API Key 时输入框、保存和取消位于密钥子行。
- **AND** 表外旧横向认证节点、独立认证步骤和重复认证操作入口 SHALL 为零。连接行可显示「待认证」以说明连接条件。

#### Scenario: 认证方式分行编辑
- **WHEN** Agent 支持账户与 API Key
- **THEN** Settings SHALL 以跨两行的认证方式标签、互斥选择及行内操作呈现。账户行提供登录或刷新；选中密钥后其所在行展示密码输入框、保存与取消；已保存的密钥在原位以掩码呈现，并可更换或移除。

#### Scenario: 完成、失败与修复原位呈现
- **WHEN** 某项完成、需维护或实际操作失败
- **THEN** 所属行 SHALL 更新结论与动作，保留其他有效项；同一失败在本页呈现一次，原始诊断可展开及复制。配置表里的检测与编辑 SHALL NOT 自行发布连接成功。

#### Scenario: 按来源身份和协议交付展示
- **WHEN** 首次检测目前支持连接的内置 Agent
- **THEN** Host SHALL 分别检测 Codex 的 CLI 和 App，Claude Code、OpenCode、Cursor 各检测一个声明来源。Cursor 的 App / CLI 标签 SHALL 对应一个检测动作；OpenCode 的版本分流复用该次观测。仅受管组件展示安装与维护行。

#### Scenario: 单一认证方式与 Provider 配置
- **WHEN** Agent 只声明一种认证方式
- **THEN** Settings SHALL 直接呈现该方式的交互。Cursor 提供账户登录，OpenCode 提供打开 Provider 配置和配置后复查；多种方式按各自交互分行呈现。

#### Scenario: 自定义和待支持项的首次与后续入口
- **WHEN** 设置页包含自定义 ACP 或仅登记待支持的 Agent
- **THEN** 首次批次 SHALL 跳过这两类。自定义 ACP SHALL 直接消费用户填写的程序、参数与环境，提供编辑自定义配置及复查；待支持项 SHALL 只展示支持状态。
