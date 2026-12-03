## MODIFIED Requirements

### Requirement: 外部环境变化被准确探测并提供最小修复

系统 SHALL 将内置程序的来源发现、布局验证和身份短探测限定到 Settings 显式发现。连接 SHALL 使用配置或已发现入口直接进行真实 ACP 初始化；Custom program、args、env 原样执行。实际失败保留原配置及诊断，不保存环境失败历史、不自动发现新入口或切换来源。

显式检测 SHALL 复用既有来源解析：CLI 通过 Provider 声明的登录 shell 命令发现，自定义 ACP 使用 Human 指定程序，codex-app 按系统应用身份在其资源范围内发现唯一受支持的包入口声明并校验相对路径、文件和范围。SHALL NOT 固定内部包目录、跟随越界符号链接、猜测歧义或借用另一来源。以上发现规则不在普通连接中执行。

Settings 显式发现 SHALL 使用既有来源定义：内置 CLI 在该请求内通过登录 shell 解析声明命令；Custom 直接使用 Human 配置，不做预先身份 ACP。普通连接消费已保存入口，不重新解析来源。对于 `codex-app`，Host SHALL 按操作系统登记的应用身份定位当前应用，在该应用资源范围内发现 CLI 包的唯一入口声明，不得把应用目录、CLI 包目录或内部二进制路径作为固定身份。Host SHALL 校验受支持的包布局、非空包内相对路径与实际文件，SHALL NOT 借用旧布局固定路径、系统 CLI 或连接器附带的运行时来掩盖失败。入口声明不是版本、认证或连接成功的证据。

#### Scenario: 外部 Agent 更新或移动

- **WHEN** 外部 Agent 自身更新或移动导致原确认路径不可用
- **THEN** 连接 SHALL 直接尝试原路径并报告实际失败，保留选择及 Settings 显式检测入口
- **AND** Human 显式检测成功后 SHALL 保存新入口；后续连接使用它，不自动重放此前请求

#### Scenario: 核对失败

- **WHEN** Settings 显式检测失败，或使用配置或已发现入口的实际连接失败
- **THEN** 系统 SHALL 经既有错误通道报告所属检测或连接的当次实际错误，保留配置与最小修复动作；检测诊断不成为持久执行资格，已发现入口仍可独立提交使用
- **AND** 实际启动或 ACP 错误 SHALL NOT 通过字符串重新分类为程序缺失、Node 版本不足或安装不可信

#### Scenario: 连接中断

- **WHEN** 已建立的连接中断或进程退出
- **THEN** 系统 SHALL 呈现中断与可复制的诊断摘要，并允许显式重试

#### Scenario: Codex App 声明当前包入口

- **WHEN** 所选 `codex-app` 安装具有受支持的包清单和可用的包内入口
- **THEN** Settings 显式发现 SHALL 读取声明并保存入口，普通连接复用保存入口；移动后的重新发现仅在下一次显式请求执行
- **AND** 版本若在显式检测取得 SHALL 仅作可选展示，连接 SHALL 继续由实际 ACP 初始化确认，Human 的运行时选择 SHALL 保持不变

#### Scenario: Codex App 包入口不可用

- **WHEN** 包清单缺失、损坏或存在多个候选、布局不支持、入口为空或越界、目标缺失或无法执行
- **THEN** Host SHALL 报告本次具体诊断，不保存失败资格，SHALL NOT 回退到其他入口或写入成功元数据
- **AND** 入口符号链接指向包外目标 SHALL 作为越界拒绝

#### Scenario: 修复 Codex App 包后重试

- **WHEN** 一次解析或身份探测失败后，外部安装已修复且 Human 显式检测该来源
- **THEN** Host SHALL 在该请求读取当前包声明并保存取得的入口；后续连接使用该输入直接尝试真实 ACP，不自动重放连接
- **AND** SHALL NOT 要求重选运行时、清除配置或重新填写可确定推导的文件路径

#### Scenario: 所有 Agent 复用来源解析规则

- **WHEN** Human 显式发现内置 Agent，或直接配置自定义 ACP Agent
- **THEN** 显式发现与正常执行 SHALL 共享来源定义，但正常执行不重新扫描来源，CLI 命令来源 SHALL 保持 Provider 定义，自定义程序 SHALL 保持 Human 配置
- **AND** 单一来源失败 SHALL 保留该来源的诊断，SHALL NOT 静默切换其他来源或把观测当作存活连接

#### Scenario: Codex App 或 CLI 包目录移动

- **WHEN** Codex App 的安装目录或应用内 CLI 包目录变化，且 Human 明确请求来源发现
- **THEN** Host SHALL 从系统登记的应用重新发现包入口，不要求用户填写内部路径或发布新的固定路径列表
- **AND** 包资源的扫描 SHALL 限于该应用且不跟随目录符号链接；存在多个入口声明时 SHALL 明确报告歧义而非猜测

#### Scenario: 连接前发现失败属于可用性观测

- **WHEN** Settings 显式发现失败，或使用已配置/保存入口的真实连接失败
- **THEN** Host SHALL 经原错误通道报告当次诊断并保留配置；取得的入口独立保存，不建立失败历史或执行门禁
- **AND** 显式发现 SHALL NOT 另建临时 ACP 身份会话；实际连接 SHALL 保留真实 ACP 初始化及其错误，不误称已连接
- **AND** ACP 初始化、配置存储、任务执行器等实际异常 SHALL 保留既有错误身份与可复制诊断，不得通过匹配错误文案判断故障类型

#### Scenario: 修复提示与重新探测

- **WHEN** 所选运行时不可用
- **THEN** Host SHALL 按其来源给出 App 安装与更新检查、CLI 登录 shell 可执行性检查、自定义程序路径与权限检查、或重新选择受支持来源的最小指引
- **AND** 界面 SHALL 提供当次可复制诊断和内置来源显式发现入口；Custom 已有配置直接尝试，不要求先检测
- **WHEN** Human 在外部修复后重新探测
- **THEN** Host SHALL 在显式请求内取得并保存必要入口；正常动作按实际输入尝试，不以诊断恢复资格，SHALL NOT 自动安装、登录、切换来源或启动连接
- **AND** 普通读取与连接 SHALL NOT 启动后台来源探测，也不自动重放失败动作

#### Scenario: Codex App 声明入口由显式检测确认

- **WHEN** Human 在 Settings 检测 codex-app，系统应用登记、受支持包声明和唯一入口可用
- **THEN** Host SHALL 保存该入口和实际身份探测结果，后续连接直接消费它
- **AND** 应用或包目录移动后的重新发现 SHALL 只在下一次显式检测执行，不要求用户填写内部路径

#### Scenario: 显式发现的来源无效或有歧义

- **WHEN** Settings 检测发现包声明缺失、损坏、多候选、布局不支持、路径为空或越界，或目标不可执行
- **THEN** owner SHALL 返回该来源当次具体失败，不持久失败、不回退其他程序或发布成功元数据
- **AND** 修复后显式检测 SHALL 可恢复该来源；旧结果不能覆盖较新的选择或检查

### Requirement: 本机运行时可执行决定 Agent 可用性与可选项

系统 SHALL 在 Settings 明确请求时发现内置 Agent 入口并保存路径与可选展示版本，普通读取与执行复用该入口。Custom program、args、env 已配置时 SHALL 直接使用，不复制到发现记录，不要求先成功探测或配置无关 Node。只有缺少实际启动必需输入时 SHALL 显示未配置；旧展示缓存、历史诊断和版本 SHALL NOT 成为执行资格。

已有可选 Node SHALL 继续供实际 Sdable MCP launcher 使用，SHALL NOT 因 native/Custom 本体进程可直接启动而丢弃该真实输入。会话实际要求 Sdable MCP bridge 时仍需真实 Node；缺少时原 owner SHALL 报告没有 MCP launcher，SHALL NOT 静默省略工具或伪造路径、版本，亦不承诺完整工具路径无 Node 可用。

持久配置缺少某个 Agent 的运行时或认证选择 SHALL 表示 Human 尚未显式选择，系统 SHALL 保持该条目缺失，不得在加载或保存时补写。需要执行时，Host SHALL 从该 Agent 当前定义的首个选项推导有效选择，并让界面、连接与元数据记录使用相同结果；推导选择 SHALL NOT 表示已配置、已认证或已连接。已有的显式选择 SHALL 保持不变。显式运行时选择若不属于当前声明的选项，连接 SHALL 在启动 Agent 前失败并报告无效选择，SHALL NOT 借用其他可执行文件路径。

系统 SHALL 在读取任何本机事实之前就呈现受支持的 Agent 列表，且该列表的存在 SHALL 只表示 SDable 支持这些 Agent，SHALL NOT 表示它们在本机可用。机器观测 SHALL 只决定列表中每个 Agent 当前的状态与可选项，且 SHALL NOT 让列表延迟出现或消失；持久记录尚在读取时，系统 SHALL 说明正在读取，读取完成但没有记录时 SHALL 显示未检查并提供 Settings 入口，SHALL NOT 以空列表或提前推断的状态代替。

显式诊断失败 SHALL 返回当次实际阶段、原因、退出状态、输出与期限，沿既有结构化错误传播；SHALL NOT 保存为执行门禁。Node 版本仅展示，无最低版本准入。

#### Scenario: 尚未取得本机事实

- **WHEN** 界面已打开而该 Agent 的环境记录尚在读取或读取后不存在
- **THEN** 系统 SHALL 始终呈现受支持列表，分别显示正在读取或未检查，不自动发起检测
- **AND** SHALL NOT 把未知解释为空列表、已缺失或已可用；连接流程 SHALL 保留固定节点和名称
- **AND** 安装完成只更新安装事实，不从头扫描本机程序

#### Scenario: 空配置或旧配置没有当前 Agent 的选择

- **WHEN** 新配置的选择映射为空，或旧配置只保存其他 Agent 的选择，且当前定义仍声明该 Agent 的选项
- **THEN** Host SHALL 在执行时使用当前定义的有效选择，使界面选择、可执行文件解析与初始化后的元数据记录一致；加载和保存 SHALL 保持缺失条目为空
- **AND** SHALL 保留已有 Agent 的显式选择及常用 Agent 列表；推导选择本身 SHALL NOT 宣称该 Agent 已配置、已认证或已连接

#### Scenario: 显式运行时选择不再受支持

- **WHEN** 持久配置为内置或自定义 Agent 显式保存了当前定义不再声明的运行时选择
- **THEN** Host SHALL 在启动 Agent 前返回该选择无效的诊断，且 SHALL NOT 借用另一个选项的可执行文件建立连接

#### Scenario: 上一次观测在重启后立即可用

- **WHEN** 重启后读取到已发现入口或已有显式配置
- **THEN** 系统 SHALL 直接使用该输入，不后台重新观测或按年龄过期
- **AND** 该记录 SHALL NOT 证明 live connection 或 Turn 资格；连接仍须实际 ACP 初始化和原有业务准入

#### Scenario: 只有一个运行时选项存在

- **WHEN** Settings 显式检测确认 Agent 多个运行时选项中只存在一个
- **THEN** 系统 SHALL 保存找到的入口，未找到项只报告本次诊断，不建立失败历史或阻断已有配置

#### Scenario: 没有任何运行时选项存在

- **WHEN** Settings 显式检测未找到该 Agent 的任何入口，且没有配置或已保存的实际入口
- **THEN** 系统 SHALL 呈现不可用与"需要先获取该 Agent"，并 SHALL NOT 提供安装、登录或连接动作

#### Scenario: Node 运行时不足以运行 Agent

- **WHEN** Node 入口已提供，但展示版本缺失或较旧
- **THEN** 系统 SHALL 允许实际尝试，不通过版本拒绝执行；native/Custom SHALL 不要求无关 Node

#### Scenario: 所选运行时失效但其他来源可用

- **WHEN** Human 所选来源不可用或已不受支持，但同一 Agent 的其他来源探测可用
- **THEN** 可用性 SHALL 以所选来源为连接依据，保留所选值并展示其诊断，不得借用其他来源使连接显得就绪
- **AND** 界面 SHALL 允许 Human 主动选择已探测可用的来源；该选择不要求先完成安装或认证，活动 Turn 的配置锁仍然生效

#### Scenario: Node 探测失败不误报为版本不足

- **WHEN** Settings 显式 Node 探测在准备输出、启动、等待、读取、退出或解析阶段失败，或在既有期限内未完成
- **THEN** 系统 SHALL 呈现实际探测失败及可取得的原因，SHALL NOT 将未取得有效版本解释为版本低于要求
- **AND** 现有配置 SHALL 保留，后续实际执行 SHALL 不因该诊断失败被拒绝

#### Scenario: 修复探测条件后显式重试

- **WHEN** Human 修复外部探测条件后通过 Settings 检测入口显式重试
- **THEN** 系统 SHALL 返回本次发现结果，不以诊断恢复执行资格
- **AND** 成功重试 SHALL NOT 自动重放此前失败的消息

### Requirement: 唯一下一步动作由分层事实推导

系统 SHALL 仅将实际需要的执行输入纳入分层下一步：真正依赖 Node 解释器的连接读取其入口，随后使用配置或已发现程序、安装身份、认证与真实连接事实。native/Custom 本体不要求无关 Node；可选展示版本、历史诊断或未检查不成为准入。需要 Sdable MCP bridge 的会话仍在真实工具启动边界要求 Node，不静默省略工具。界面 SHALL 直接投影该动作与分层事实，且 SHALL NOT 自行推导第二套修复策略。

系统 SHALL 区分生命周期动作与维护动作。生命周期动作是上述唯一的动作，决定该 Agent 能否进入下一步；维护动作由系统投影，与生命周期动作并列呈现，且 SHALL NOT 取代、覆盖或阻挡它。已安装且通过校验的连接组件存在更新的目录版本 SHALL 只作为维护动作呈现，SHALL NOT 使该 Agent 不可连接或不可输入。

使用受管连接组件的 Agent SHALL 把该组件的安装状态与已安装版本作为分层事实的一部分呈现（未安装时呈现未安装），并 SHALL 让针对它的维护动作与该事实并列；生命周期动作位 SHALL 只承载连接、认证、安装或修复这一类动作，SHALL NOT 同时承载组件维护。

#### Scenario: 无可用运行时时不提供登录

- **WHEN** 本机运行时可执行缺失
- **THEN** 系统 SHALL 呈现不可用原因，且 SHALL NOT 因认证状态未知而提供登录动作

#### Scenario: 安装层未就绪时不提供连接

- **WHEN** 连接组件未安装或需要修复
- **THEN** 系统 SHALL 只提供安装或修复动作，且 SHALL NOT 同时提供登录或连接动作

#### Scenario: 连接组件存在更新版本

- **WHEN** 已安装且通过校验的连接组件在目录中有更新的版本
- **THEN** 系统 SHALL 保留该 Agent 的连接动作与输入准入，并把更新作为并列的维护动作呈现
- **AND** SHALL NOT 因该更新把 Agent 呈现为未就绪或阻止新的 Turn

#### Scenario: 受管连接器连接失败时可达更新

- **WHEN** 受管连接组件的连接尝试失败，而本机 Agent 可能已经前进到更新的 ACP 版本
- **THEN** 系统 SHALL 在失败处同时提供连接动作与该 Agent 的维护动作
- **AND** 维护 SHALL 分为显式探测和独立升级：先刷新目录，只在确认更高版本后提供升级按钮；目录没有更晚版本或探测失败时 SHALL 如实报告且不安装

#### Scenario: 组件版本与针对它的维护动作同处

- **WHEN** 该 Agent 使用受管连接组件
- **THEN** 系统 SHALL 呈现该组件的安装状态与已安装版本（未安装时呈现未安装），并把针对它的维护动作放在同一处
- **AND** 生命周期动作位 SHALL NOT 同时出现组件维护动作

#### Scenario: 运行时探测失败的下一步

- **WHEN** Node 已就绪但所选 Agent 运行时不可用
- **THEN** 下一步 SHALL 为修复后的重新探测，同时允许显式选择已探测可用的来源，SHALL NOT 提供登录或连接作为该故障的修复动作
- **AND** 所有界面 SHALL 消费同一 Host 投影的修复类型与动作，不得各自解释技术错误字符串
