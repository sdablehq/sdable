## ADDED Requirements

### Requirement: 模型发现按调用作用域交接原生资源

读取目录时调用方 SHALL 提交所选接入与草稿或一次性查询作用域；读取参数时再提供目标模型身份。适配器 SHALL 从适用目录或原生会话取得目录与模型参数。Host SHALL 按 Agent、认证身份和连接配置隔离目录，按作用域管理原生资源。首条 Human 消息接纳时才创建正式 Sdable Session 与 Turn。普通临时发现不发送 Prompt、不进入 Chat Rail、不写 Provider transcript。正式派发前按当前会话配置确认选择。

适配器 SHALL 分别提供当前可读取的配置、当前可修改的范围及其依据。页面可展示已读值，按照当前可修改范围开放选择。模型出现在目录中只证明该查询作用域可见。

#### Scenario: 正式 Session 的能力目录已经变化

- **WHEN** 首条消息建立正式 Provider Session，且其 config options 不再包含 Draft 中选择的模型或能力值
- **THEN** Host SHALL 在发送 Prompt 前拒绝该不再有效的选择并保留可重试 Draft
- **AND** SHALL NOT 静默改用另一模型、推理强度或速度

#### Scenario: 同一草稿改选模型后先前查询才返回

- **WHEN** 同一草稿先选模型 M 再选模型 N，M 的参数查询在改选后返回
- **THEN** Composer SHALL 保持 N 为当前选择，展示 N 的参数或其加载状态；M 的结果只可更新 M 仍适用的目录事实
- **AND** 首发 SHALL 按草稿最终选择在正式会话确认配置

#### Scenario: 目录查询与草稿准备按各自作用域收束

- **WHEN** 读取参数已取得原生会话，一次性查询结束或所属草稿被放弃
- **THEN** Host SHALL 回收该作用域持有的资源；继续使用的草稿可在首发接纳后将同一绑定交给正式会话。

#### Scenario: 能读取当前模型但会话只允许查看

- **WHEN** 适配器返回当前模型及档位，并确认该作用域为只读
- **THEN** 页面 SHALL 展示可读结果并呈现只读状态；仅打开菜单不向原生端提交变更。

### Requirement: 显式探测按实际来源更新入口

显式发现 SHALL 由适配器解析来源。正常连接复用已绑定入口；真实失败保留原选择与显式重试入口。

#### Scenario: 外部 Agent 更新或移动

- **WHEN** 外部 Agent 自身更新或移动导致原确认路径不可用
- **THEN** 系统 SHALL 程序移动后报告旧路径实际失败，显式重新发现成功才保存新入口，不重放请求。

#### Scenario: 核对失败

- **WHEN** Settings 显式检测失败，或使用配置或已发现入口的实际连接失败
- **THEN** 系统 SHALL 保留检测或连接阶段的实际错误，不按字符串将 ACP 或启动失败改成缺程序、低版本或安装不可信。

#### Scenario: 连接中断

- **WHEN** 已建立的连接中断或进程退出
- **THEN** 系统 SHALL 断连或进程退出时发布中断原因，允许明确重试。

#### Scenario: 显式发现的来源无效或有歧义

- **WHEN** Settings 检测发现包声明缺失、损坏、多候选、布局不支持、路径为空或越界，或目标不可执行
- **THEN** owner SHALL 返回该来源当次具体失败，不持久失败、不回退其他程序或发布成功元数据
- **AND** 修复后显式检测 SHALL 可恢复该来源；旧结果不能覆盖较新的选择或检查

### Requirement: 按所属接入的版本记录选择原生接口

系统 SHALL 在 Human 显式发现接入入口、完成所选运行时接入准备或显式刷新 Agent 信息／模型时，由该 Agent 所属适配器判定其接口大版本，并将实际版本与大版本随同一运行时入口记录保存。一次请求 SHALL 复用已取得的版本观测，不为模型、认证和连接消费者分别运行版本探测。各 Agent SHALL 使用各自的判定规则；没有版本专属接口需求的 Agent SHALL 继续使用现有路径，不要求共同的版本格式或人为划分版本系列。

页面读取、应用重启、后台模型目录重建、普通连接／重连及发送消息 SHALL 消费已保存记录，SHALL NOT 为大版本分流再次执行版本探测。大版本只决定接口选择，SHALL NOT 表示连接、认证或 Turn 准入成立。

#### Scenario: 后续场景与重启复用记录

- **WHEN** 已保存有效大版本且运行时选择未变，页面读取、重启、自动模型发现、连接重建或消息发送发生
- **THEN** Host SHALL 使用该入口已保存的大版本选择实现，版本探测子进程调用次数 SHALL 为零
- **AND** 必要的 ACP 初始化和模型读取 SHALL 按原合约执行

#### Scenario: 显式刷新后旧发现结果迟到

- **WHEN** 版本切换成功后返回旧请求结果
- **THEN** Host SHALL 使旧目录及其在途读取失效；刷新失败保留原观测与诊断。

#### Scenario: 并发刷新和运行时切换

- **WHEN** 版本确认尚未完成时运行时输入已改变，或同一输入存在并发刷新
- **THEN** Host SHALL 复用既有请求合并与发布顺序规则；旧输入或已失效请求的版本和模型结果 SHALL NOT 覆盖当前记录
- **AND** 切换到另一入口 SHALL NOT 借用原入口的大版本

## REMOVED Requirements

### Requirement: 预会话能力发现不建立 Conversation Session

**Reason**: 旧条款同时拥有公共结果和适配器验证，按权威归属拆分。

**Migration**: 公共场景由「模型发现按调用作用域交接原生资源」承接，provider-claude 和 provider-cursor 承接本家发现和清理场景。同步更新对应 coverage 引用。

### Requirement: 外部环境变化被准确探测并提供最小修复

**Reason**: 按领域结果与原生协议拆分责任。

**Migration**: 公共场景移至「显式探测按实际来源更新入口」，专有场景归 provider-codex。迁移对应 Scenario 的 coverage 和现有用例。

### Requirement: Agent 接口大版本仅在显式接入或刷新时确认

**Reason**: 按领域结果与原生协议拆分责任。

**Migration**: 公共场景移至「按所属接入的版本记录选择原生接口」，专有场景归 provider-opencode。迁移对应 Scenario 的 coverage 和现有用例。

## MODIFIED Requirements

### Requirement: 模型目录由 Host 在应用运行期发现

每次 App 进程启动时，Host SHALL 为已验证且采用启动发现的 Conversational Agent 独立发现模型目录，仅在进程内保存。失败不能回退旧磁盘目录。按 Agent 和输入代次去重、失效并拒绝迟到观察；页面挂载不触发发现。采用按需发现的接入在用户打开菜单时读取列表，选定模型后读取参数；已有有效列表在进程内复用。按已保存的意图直接执行时由真实会话读取并确认所选配置。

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

### Requirement: Agent 目录与安装产物由 manifest 驱动且可校验

系统 SHALL 从既有 Agent 目录获取可安装 Agent 的 manifest，并据此解析来源、版本与启动方式。系统 SHALL 保留可在离线状态下解析的本地目录快照，且 SHALL NOT 用宿主包名或版本代替目录来源。Host SHALL 只接受该内置 Agent 已支持的包身份。

安装提交 SHALL 使用既有制品记录保存身份和入口，正常连接与状态读取 SHALL 复用该记录，不重复身份或完整性探测。诊断失败 SHALL NOT 持久化为执行或维护门禁，外部材料变化 SHALL 由实际读取和运行暴露。原安装、升级、交付验证与原子发布保留。

#### Scenario: 从目录安装 Agent

- **WHEN** Human 选择目录中的一个 Agent 进行安装
- **THEN** 系统 SHALL 按 manifest 解析来源与版本，并在安装后校验产物身份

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

- **WHEN** Human 从一个 Runtime option 切换到能力矩阵或执行契约不同的 runtime contract
- **THEN** 系统 SHALL 关闭旧 Live Connection、清除旧 Catalog 并使对应 意图 模型能力选择失效
- **AND** Runtime option 只改变安装来源但保持相同 contract 时 SHALL 保留 意图 选择

#### Scenario: 旧的扁平选择配置仍然存在

- **WHEN** Host 读取仍使用 `customExecutables` 或 `apiKeyAdapters` 的旧 Agent 配置
- **THEN** 系统 SHALL 明确拒绝该旧配置并投影启动诊断
- **AND** SHALL NOT 静默迁移、兼容读取或与新的结构化 Selection 双轨执行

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

- **WHEN** Human 在「设置 → Agent 连接」查看同时提供账户和密钥登录的 Agent 并切换认证方式
- **THEN** 当前 Tab 的整页 SHALL 仅呈现一个「认证方式」组，位于配置表内。选择账户时唯一登录入口位于账户子行；选择 API Key 时输入框、保存和取消位于密钥子行。
- **AND** 表外旧横向认证节点、独立认证步骤和重复认证操作入口 SHALL 为零。连接行可显示「待认证」以说明连接条件。

#### Scenario: 认证方式分行编辑
- **WHEN** Agent 支持账户与 API Key
- **THEN** Settings SHALL 以跨两行的认证方式标签、互斥选择及行内操作呈现。账户行提供登录或刷新；选中密钥后其所在行展示密码输入框、保存与取消；已保存的密钥在原位以掩码呈现，并可更换或移除。

#### Scenario: 完成、失败与修复原位呈现
- **WHEN** 某项完成、需维护或实际操作失败
- **THEN** 所属行 SHALL 更新结论与动作，保留其他有效项；同一失败在本页呈现一次，原始诊断可展开及复制。配置表里的检测与编辑 SHALL NOT 自行发布连接成功。

#### Scenario: 按来源身份和协议交付展示

- **WHEN** 显式检测某个接入
- **THEN** Host SHALL 每个已声明入口执行一次检测，同一来源的多个展示标签复用该观察；仅受管组件展示安装与维护行。

#### Scenario: 单一认证方式与 Provider 配置

- **WHEN** 接入声明一种或多种认证方式
- **THEN** Settings SHALL 直接呈现单一方式的实际交互；多种方式分行呈现。

#### Scenario: 自定义和待支持项的首次与后续入口
- **WHEN** 设置页包含自定义 ACP 或仅登记待支持的 Agent
- **THEN** 首次批次 SHALL 跳过这两类。自定义 ACP SHALL 直接消费用户填写的程序、参数与环境，提供编辑自定义配置及复查；待支持项 SHALL 只展示支持状态。
