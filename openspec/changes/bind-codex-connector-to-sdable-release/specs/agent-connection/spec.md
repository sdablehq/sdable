## MODIFIED Requirements

### Requirement: 唯一下一步动作由分层事实推导

系统 SHALL 仅将实际需要的执行输入纳入分层下一步：真正依赖 Node 解释器的连接读取其入口，随后使用配置或已发现程序、安装身份、认证与真实连接事实。native/Custom 本体不要求无关 Node；可选展示版本、历史诊断或未检查不成为准入。需要 Sdable MCP bridge 的会话仍在真实工具启动边界要求 Node，不静默省略工具。界面 SHALL 直接投影该动作与分层事实，且 SHALL NOT 自行推导第二套修复策略。

系统 SHALL 区分生命周期动作与维护动作。生命周期动作决定该 Agent 能否进入下一步；维护动作由 Host 投影，与生命周期动作并列呈现，SHALL NOT 取代、覆盖或阻挡它。已安装且通过校验的组件存在有效更新候选 SHALL 只作为维护事实，SHALL NOT 因此使 Agent 不可连接或不可输入。

受管组件的安装状态、已安装版本与针对它的维护动作 SHALL 同处呈现；生命周期动作位 SHALL 只承载连接、认证、安装或修复。Host 确认所选客户端与 Connector 实际协议不兼容时 SHALL 阻挡新的连接或 Turn 并保留诊断与维护路径，SHALL NOT 中止正在执行的 Turn。目录更新、未知兼容性和检查失败 SHALL NOT 被解释为已确认协议不兼容。

#### Scenario: 无可用运行时时不提供登录
- **WHEN** 本机运行时可执行缺失
- **THEN** 系统 SHALL 呈现不可用原因，且 SHALL NOT 因认证状态未知而提供登录动作

#### Scenario: 安装层未就绪时不提供连接
- **WHEN** 连接组件未安装或需要修复
- **THEN** 系统 SHALL 保留安装或修复这个生命周期步骤，不提前提供登录或连接
- **AND** 目标候选尚未确认时 SHALL 按检查状态提供等待或重试，不安装未知材料

#### Scenario: 连接组件存在更新版本
- **WHEN** 已安装且通过校验的连接组件有更新的有效候选
- **THEN** 系统 SHALL 保留该 Agent 的连接动作与输入准入，并把更新作为并列的维护动作呈现
- **AND** SHALL NOT 因该更新把 Agent 呈现为未就绪或阻止新的 Turn

#### Scenario: 目录检查期间保留连接与认证动作
- **WHEN** 已有有效安装且生命周期下一步为连接或认证，启动、定期或手动目录检查仍在进行
- **THEN** Settings、首次引导及连接提示 SHALL 保留该生命周期动作的名称、可用性与实际回调，不以检查进度替换或拦截它
- **AND** 检查进度 SHALL 只影响组件维护；实际安装或本机运行时刷新仍按自身忙碌事实限制冲突操作

#### Scenario: 受管连接器连接失败时可达更新
- **WHEN** 受管连接组件的连接尝试失败，而本机 Agent 可能已独立更新
- **THEN** 系统 SHALL 保留实际连接诊断及同一 Host 检查/更新入口；未确认协议不兼容时 SHALL 保留连接重试
- **AND** 已有有效更新候选时 SHALL 直接提供目标版本与更新动作，否则 SHALL 提供检查或检查失败重试；检查 SHALL NOT 安装
- **AND** 候选 SHALL 不以 App 新发版为前提，确认实际不兼容时仍 SHALL 保留维护路径

#### Scenario: 组件版本与针对它的维护动作同处
- **WHEN** 该 Agent 使用受管连接组件
- **THEN** 系统 SHALL 呈现该组件的安装状态与已安装版本，并把针对它的维护动作放在同一处
- **AND** 生命周期动作位 SHALL NOT 同时出现组件维护动作

#### Scenario: 客户端更新后确认协议不兼容
- **WHEN** 所选客户端独立更新后，Host 的实际协议检查确认其与当前 Connector 不兼容
- **THEN** Host SHALL 保留具体诊断并阻挡新的连接或 Turn，SHALL NOT 终止既有 Turn
- **AND** 系统 SHALL 允许检查候选；没有候选时保留原因，不推断可以升级
- **AND** 显式维护完成后 SHALL 重新执行受影响的实际配置或连接验证，不从安装成功推断兼容恢复

### Requirement: 连接组件维护按 Agent 隔离并先探测更新

系统 SHALL 按 Agent 身份投影检查、安装的进度、结果和错误；切换 tab SHALL NOT 将其他 Agent 的操作投影到当前 Agent。不支持会话能力的 Agent SHALL 排在支持的 Agent 之后。自动检查和手动检查 SHALL 使用同一 Host 路径；只有 Host 确认有效候选且 Human 确认所显示目标后才 SHALL 安装。检查、安装、配置验证与连接 SHALL 明确区分，失败 SHALL 保留原 owner 的错误身份并允许显式重试。

Host SHALL 在安装前及原子提交前复核当前所选客户端身份、执行基础、所选 Agent 的完整目录条目、Registry、精确包版本、完整性和适用支持证据。所选条目变化、撤回或无法核验 SHALL 拒绝旧候选，不静默改装。整体目录版本、归档完整性和内容摘要 SHALL 用于获取核验及审计，SHALL NOT 因仅另一 Agent 条目变化就使所选候选失效。

若替换材料被在途 Session/Turn 占用，Host SHALL 拒绝本次维护且不改安装材料，待结算后允许显式重试。维护 SHALL NOT 终止已有 Turn、热替换、排队自动执行或在连接时隐式下载。既有超时、staging、材料校验及原子发布语义 SHALL 保持有效。

#### Scenario: 安装中切换 Agent
- **WHEN** Human 安装 A 的连接组件并切换到 B
- **THEN** B SHALL 不显示 A 的进度或错误，返回 A SHALL 仍能看到 A 的当前操作

#### Scenario: 探测未发现更新或失败
- **WHEN** 自动或手动检查没有有效更新候选，或者目录读取/验证失败
- **THEN** 系统 SHALL 分别显示检查成功且无更新或具体可重试错误，SHALL NOT 安装或持续显示安装中
- **AND** 旧候选不可被当成本次已确认结果，已有有效安装、连接与 Turn SHALL 不因目录失败被删除或判为不兼容

#### Scenario: 探测确认更新后升级
- **WHEN** Host 确认有有效更新且 Human 点击显示了目标版本的更新动作
- **THEN** Host SHALL 核对该确认仍对应自己的候选，再沿用既有安装发布路径
- **AND** 成功或失败后 SHALL 结束该 Agent 的忙碌投影；提交前失败保留旧安装，成功仅确认交付事实

#### Scenario: 候选在安装前发生变化
- **WHEN** Human 确认目标后，安装前或提交前发现所选 Agent 的条目、包材料、Registry 或适用基础变化，条目撤回，或无法重新核验
- **THEN** Host SHALL 拒绝本次安装提交并要求重新检查，保留旧安装与具体诊断
- **AND** SHALL NOT 使用另一版本、旧缓存目录或其他来源继续安装

#### Scenario: 共享目录只更新另一 Agent
- **WHEN** 检查后官方目录换了版本或摘要，但只改变另一 Agent 的条目，所选条目及本地适用基础未变
- **THEN** Host SHALL 验证新目录本身和所选条目后允许继续原精确候选
- **AND** SHALL 保留真实目录审计依据，SHALL NOT 以整个目录身份变化为由拒绝或改装

#### Scenario: 在途 Turn 占用安装材料
- **WHEN** 显式维护会替换在途 Session/Turn 正在使用的连接组件材料
- **THEN** Host SHALL 返回该 Agent 的忙碌原因且不修改安装材料
- **AND** 当前 Turn SHALL 继续，占用结算后 Human 可显式重试，其他 Agent 的维护事实不被改写

#### Scenario: 安装中断后重新读取
- **WHEN** 安装在暂存或提交前中断，随后 Host 重启或重读安装事实
- **THEN** Host SHALL 读取最近已提交的完整安装并保留诊断
- **AND** SHALL NOT 将暂存半成品投影为安装成功，Human 可显式重试

#### Scenario: 安装提交后重启
- **WHEN** 新安装已原子提交，但完成响应或后续进程被中断
- **THEN** Host 重启后 SHALL 读取已提交的新安装，不因缺少响应恢复旧安装或重放安装
- **AND** 配置测试和连接状态 SHALL 按各自真实事实重新确认

## ADDED Requirements

### Requirement: 受管连接组件独立发布并保留兼容事实

当前 Managed Connector SHALL 具有各自独立制品身份与精确版本。Codex 与 Claude Code SHALL 使用经验证的精确上游原包。Native ACP Agent SHALL NOT 被要求额外安装 npm Connector。外部 Agent 客户端继续由用户管理。

官方目录 SHALL 独立于 App 更新，App 只拥有自身协议/能力与已支持包身份约束。目录 SHALL 保留精确 Host 版本、客户端版本、能力及真实 evidence 引用，未知范围保持未知。官方 latest、目录版本、下载和安装事实 SHALL NOT 代替实际配置测试、协议初始化或真实 Turn；未受支持的包身份和材料替换 SHALL 在提交前拒绝。

候选 SHALL 复用 nullable `upstreamVersion`、`verifiedAgainst` 和当前 `selectedClient` 事实。精确 Host／客户端版本、支持记录及 evidence SHALL 只保留为验证范围和审计事实；空记录、null 与不匹配 SHALL NOT 等同实际不兼容、授予能力或单独关闭已协商成立的 Steering，也 SHALL NOT 被描述为该版本已经验证。当前目录声明能力限于既有 steering。Host SHALL 依据当前存活 ACP 连接声明的能力和适用安全空闲契约决定 Steering 支持，并校验实际连接器制品身份、版本、完整性及与实际启动制品一致的 `agentInfo`；目录记录 SHALL NOT 代替本次协商或授权旧声明。安装、目录与发布的材料及适用支持证据复核 SHALL 继续遵循各自既有边界。

#### Scenario: App 未更新时获得 Connector 兼容修复
- **WHEN** App 版本未改变，官方目录纳入经验证的较新 Connector
- **THEN** Host SHALL 能发现并显式安装该精确版本，其他 Agent 的安装与连接事实保持不变
- **AND** 同一制品在多个 App 版本的支持结论 SHALL 各自受真实验证范围约束

#### Scenario: 官方目录拒绝不支持的包身份或字节
- **WHEN** 目录声明的包身份不受 App 支持，或归档与该精确目录条目的完整性不符
- **THEN** Host SHALL 拒绝该候选并保留诊断，已安装组件及 Turn 保持原事实

#### Scenario: 安装成功但实际兼容性未验证
- **WHEN** 精确制品安装成功，但所选客户端的配置或协议测试尚未通过
- **THEN** Host SHALL 只投影交付完成和真实未测试/失败维度
- **AND** SHALL NOT 宣称已连接或可完成 Turn，真实兼容由相应实际验证确认

#### Scenario: 精确验证证据才声明 Connector 能力
- **WHEN** 候选包含 Host/client/capabilities/evidence 支持记录
- **THEN** Host SHALL 仅将与实际验证身份精确匹配且有真实证据的记录表述为已验证范围；其他范围 SHALL 保持未知，不将记录作为 Steering 能力授权门禁
- **AND** null、空集合或不匹配 SHALL 不等同实际不兼容或能力授权，也 SHALL NOT 单独关闭满足当前 ACP 声明、安全空闲契约及实际制品身份与完整性校验的 Steering
- **AND** Steering 支持结论 SHALL 来自当前应用进程内 Agent 首次成功初始化的能力清单；UI SHALL 分别投影 Host 的固定支持和当前可操作状态。实际请求 SHALL 仍受当前存活连接和安全空闲契约约束
- **AND** Codex 原包的默认 Steering SHALL 消费「Steering 可用性按实际连接的协商契约确定」定义的上游请求级安全空闲契约；其余连接使用普通 Queue。
- **AND** 首次初始化缺少能力声明、缺少适用契约或无法确认后端能力时 SHALL 只关闭 Steering 并保留诊断；普通会话能力独立成立时 SHALL 继续允许普通消息排队，实际初始化失败 SHALL 仍按连接失败处理

#### Scenario: 安装或发布前客户端与支持证据变化
- **WHEN** 目标确认后到安装提交前，当前客户端身份或所选条目的适用支持证据发生变化
- **THEN** Host SHALL 以当前运行期事实重新核对并拒绝不再适用的提交
- **AND** SHALL 保留旧安装，允许 Human 重新检查并确认目标

### Requirement: 官方连接器目录作为 npm 数据包消费

Codex 与 Claude Code SHALL 共享 `@sdable/connector-catalog` 官方目录。目录包 SHALL 独立版本化，按构建环境选定的标签发现版本（production 为 stable，test 为 test）；Host SHALL 先解析精确目录版本和归档完整性，验证归档包名/版本后读取固定 JSON，SHALL NOT 安装或执行目录包、生命周期脚本或其依赖。

目录 SHALL 使用受支持 Schema；每个条目 SHALL 声明已支持 Agent、固定包身份、精确版本、合法入口、制品完整性、更新说明及已有兼容证据。目录自身的完整性与所引用 Connector 的完整性 SHALL 分别核验；来源、格式、身份或材料无法确认时不产生可安装候选，不回退其他标签、ACP Registry 或 App 附带版本。

所有新检查 SHALL 只使用统一应用配置注入的目录包、标签和 Registry。旧手填 URL、来源记忆选择、packaged bootstrap 及其运行入口 SHALL 删除；旧来源文件退出配置与候选选择，SHALL NOT 自动转换成新来源。历史安装出处、支持记录和材料身份 SHALL 按其原格式、原义及原字节保留，不能重写成新目录事实。

#### Scenario: 首次使用从官方 npm 目录发现候选
- **WHEN** 新用户准备安装 Codex 或 Claude Code Connector
- **THEN** Host SHALL 从注入的 Registry 解析当前构建选定的标签目录包，取得并核验精确目录与对应条目
- **AND** 用户 SHALL 无须填写来源或选择 packaged，即可在依赖就绪且候选有效时确认目标安装

#### Scenario: 目录归档只作为数据读取
- **WHEN** Host 下载目录包
- **THEN** SHALL 校验目录包身份、完整性、受支持 Schema 和安全归档后读取 JSON
- **AND** 含执行入口、安装脚本、运行依赖或非法归档的目录 SHALL 被拒绝，整个过程 SHALL NOT 执行包内代码

#### Scenario: 目录变化不隐式降级已安装组件
- **WHEN** 当前通道标签改指另一个目录版本，而该 Agent 条目不高于当前有效安装或已撤回
- **THEN** Host SHALL 不产生更新/降级安装动作，保留当前安装与实际连接事实
- **AND** 被撤回的既有候选 SHALL 不再授权安装，缺少组件时无有效候选 SHALL 如实说明

#### Scenario: 旧来源配置不再参与选择
- **WHEN** 新流程启动时存在旧 HTTPS 来源快照、mutable catalog 或 App 附带目录
- **THEN** Host SHALL 只使用注入的官方目录配置，旧入口及参数 SHALL 不再可达
- **AND** 既有有效安装仍可使用，历史出处和支持记录保持原值，SHALL NOT 迁移成新官方目录身份

### Requirement: 连接器检查由 Host 自动执行并统一投影

Host Connector owner SHALL 持有运行期检查结果、最后检查时间、候选、进度与错误，并按 Agent 投影。应用启动后 SHALL 异步检查，运行期间按注入间隔检查，默认六小时；进入 Settings 时无结果或结果过期 SHALL 刷新，并保留 Human 手动检查。所需运行时基础未就绪时 SHALL 保留未检查及原因，条件具备后继续，不阻塞应用打开或跳过既有准备步骤。

同一检查基础上的重叠请求 SHALL 合并；共享目录获取后分别验证 Agent 条目，单个 Agent 的条目/维护失败不得污染其他 Agent 的安装与连接事实。配置、客户端或执行基础变化后，过期检查响应 SHALL NOT 覆盖当前结果。检查 SHALL 仅获取目录及必要已有观测，不安装、登录、启动会话或发送 Prompt。

Settings、首次引导及连接失败入口 SHALL 读取同一 Host 状态。已发现候选在关页重开后仍可见，重启后重读已提交安装并重新检查。界面 SHALL 显示当前/目标版本、更新说明、具体错误和相应动作，不保留来源编辑或另一步候选选择；点击安装/更新本身确认已显示的目标。技术来源仅作只读详情，打开详情不额外触发检查。

#### Scenario: 启动和定期检查只发现更新
- **WHEN** App 启动后所需基础就绪，或运行期到达检查间隔
- **THEN** Host SHALL 异步检查官方目录并投影候选，默认间隔为六小时
- **AND** SHALL NOT 自动安装、登录、开始会话或发送 Prompt，现有连接和 Turn 不受检查影响

#### Scenario: 取消退出后恢复定期检查
- **WHEN** 退出待决或退出失败期间跨过定期检查时点，随后 Human 取消退出使应用继续运行
- **THEN** Connector owner SHALL 在退出准入拒绝期间跳过检查，并在准入恢复后由同一调度循环继续按既有间隔检查
- **AND** SHALL NOT 因一次临时拒绝永久结束调度，也不创建重复调度器或重放安装

#### Scenario: 设置结果过期和手动检查
- **WHEN** Human 进入 Settings，检查结果缺失或超过配置间隔，或主动点击检查更新
- **THEN** Host SHALL 刷新结果；未过期的普通重新打开 SHALL 复用已有结果
- **AND** 界面只读展示检查进度，成功无候选与检查失败 SHALL 分开呈现

#### Scenario: 重复检查与过期响应
- **WHEN** 启动、定时与多个界面检查请求重叠，或请求期间客户端/执行基础变化
- **THEN** Host SHALL 合并同基础请求并使旧基础结果失效
- **AND** 晚到的旧成功或旧失败 SHALL NOT 覆盖当前结果，单个 Agent 忙碌不改写另一 Agent 状态

#### Scenario: 设置引导和失败入口共享检查结果
- **WHEN** 已发现某 Agent 候选，Human 切换 Agent、关闭设置再打开，或从引导/连接失败处查看
- **THEN** 各入口 SHALL 显示同一 Host 候选及目标版本，不丢失结果或重新要求选择来源
- **AND** 点击安装/更新 SHALL 确认所显示目标，Host 变化后旧界面确认不能静默安装新目标

#### Scenario: 重启后重新检查而不重放安装
- **WHEN** App 在已检查或安装完成后重启
- **THEN** Host SHALL 读取最近已提交安装并重新检查官方目录
- **AND** SHALL NOT 从旧界面状态或旧检查记录恢复安装授权、自动排队或重放维护
