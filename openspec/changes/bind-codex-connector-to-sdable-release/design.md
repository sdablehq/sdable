# 设计：统一 npm 目录与 Host 连接器维护

## 权威与问题归集

Current `agent-connection` 仍为已成立基线；本 Change 的 [连接差量](specs/agent-connection/spec.md) 和 [发布差量](specs/release-verification/spec.md) 拥有拟议行为。配置来源及窄类型注入复用 [统一应用配置](../unify-application-configuration/design.md)，不新增配置服务。

| 现象、触发与证据 | 最早可控边界与统一修法 | 关联路径 |
| --- | --- | --- |
| 首次安装/更新需用户填写来源；`support.rs::selected_source` 读取显式值、packaged 或记忆 | Connector 消费已注入的固定目录配置，删除旧来源选择和写记忆入口 | Codex/Claude、Settings、首次引导、连接失败处 |
| `agentConnection.ts` 在 hook 内保存候选，生命周期随界面实例 | Host 持有运行期检查结果，界面读取同一状态与事件 | 切 Agent、关页重开、多个入口 |
| `candidates.rs::confirm_candidate` 比较完整 catalog SHA-256 | 复核所选 Agent 的完整条目及其客户端/材料；全目录身份只作获取完整性和审计 | 同一目录只更新 Codex 或 Claude、安装前与提交前 |

上述三组属于同一个维护闭环。本轮仅确定统一修法；未修改运行实现，不把原错误路径已检查写成修复完成。原有配置测试、连接准入、错误传播、材料占用和安装提交边界继续复用。

| 事实 | 唯一 owner / 生产者 | 消费者与生效范围 |
| --- | --- | --- |
| 目录包、标签、Registry、检查间隔 | 应用配置构建边界 | Host Connector；构建固化，只读注入 |
| 官方目录内容与 stable 指向 | SDable 发布流程 / npm Registry | Host 发现候选；目录发布不等于安装授权 |
| Connector 精确制品 | Codex 为 SDable；Claude 为上游 | 目录生产、材料核验、既有 npm 安装 |
| 当前客户端身份、已安装材料、在途占用 | 既有 Host runtime discovery / Connector / Session owner | 候选适用性、维护准入、实际连接 |
| 检查结果、候选、进度、错误 | Host Connector 运行期状态 | Settings、引导、失败入口；按 Agent 投影 |
| 配置测试、协议能力与真实 Turn | 原有协议和执行边界 | 连接及能力准入，不由目录或安装成功替代 |

## 成熟方案与采用边界

| 方案 | 执行、权威与失败恢复 | 采用决定 |
| --- | --- | --- |
| npm 精确版本与 [dist-tags](https://docs.npmjs.com/cli/v11/commands/npm-dist-tag/) | 包版本是固定材料，标签是可变发现入口；可先上传版本、核验，再单独改标签 | 采用标准包、Registry 完整性和 stable 标签；无需另托管可变 JSON 或设计签名/更新协议 |
| [npm publish](https://docs.npmjs.com/cli/v11/commands/npm-publish/) | 相同包名/版本不能重发；Registry 提供归档完整性，发布与客户端实际适用性分开 | 目录每次内容变化发新版本；Connector 使用精确版本，不以可下载代替兼容证明 |
| [npm Trusted Publishing](https://docs.npmjs.com/trusted-publishers/) | npm 端绑定具体 CI 仓库/工作流，使用短期身份；发布和 dist-tag 权限分别配置 | 后续自动发布采用此边界；本轮不创建权限或工作流，公开归属与凭据分开 |
| 仓库既有 Connector 安装器 | 按 Agent 安装、超时、staging、完整性检查、占用拒绝及原子提交 | 直接扩展；不把 Connector 接入 Preview/Tilt 的另一套生命周期 |

npm 的标准能力已覆盖分发和发现。stable 是 SDable 选择的标签语义，不是 npm 的兼容认证。暂不引入多通道、推送服务、后台自动安装或通用下载框架。

## 目录数据包与两种制品

目录发布身份为 `@sdable/connector-catalog`，独立于 App 和 Connector 的版本。归档包含 `package.json`、固定位置的 `catalog.json` 及必要说明/许可，不含运行入口、安装脚本或运行依赖；Host 按数据归档读取，不调用 npm install、import、require 或执行其中代码。

目录沿用已有 catalog 的版本化 Schema 和已支持 adapter 集合，条目承载下列最小事实：

| 字段语义 | 生产方式 / 消费者 |
| --- | --- |
| `adapter`、固定包身份及合法入口 | 既有 integration/catalog 声明；不能靠远端目录增加未知 Agent 或互换派生包 |
| 精确 Connector `version`、`integrity` | 从实际发布的精确制品取得；发布验证与 Host 安装复核共同消费 |
| `releaseNotes` | 发布者提供本次变化说明；用户在确认安装目标时读取，不能伪造验证结论 |
| nullable `upstreamVersion` | 派生包真实上游出处；缺失保持未知 |
| nullable `verifiedAgainst` | 既有精确 Host/client/capabilities/evidence 记录；无真实证据不补写 |

新增字段须在既有 catalog owner 明确 Schema 版本和验证器；目录包版本与 JSON Schema 版本是不同事实。旧 v2 文件可作为生产迁移输入核对，但不能继续作为有效运行来源或静默回退。未知格式拒绝；不为单次字段扩展另建目录模型。

Codex 由现有 `connectors/codex` 产出 `@sdable/codex-acp`，保留固定上游、补丁、许可证与可离开工作树安装的闭包。相同上游的 SDable 修订必须发布新包版本。Claude 直接引用 `@agentclientprotocol/claude-agent-acp` 的已验证精确版本，不复制成 `@sdable` 包，也不建立空源码包。仅更新 Claude 目录项不要求 Codex 或 App 发版。

## 获取、核验与适用性

Host 从配置的 Registry 解析 `@sdable/connector-catalog@stable`，取得精确版本、tarball 地址和 SRI，再下载并核对该版本的归档、包身份、目录 Schema 和受支持条目。标签只负责发现；一次读取绑定一个精确版本，不混用标签变化前后的元数据与字节。

production 配置使用 `https://registry.npmjs.org/`；test 使用本机 Registry 中同名目录包和准备好的完整制品。目录、Connector 元数据、归档与依赖实际下载都受同一环境约束。所选来源不可达、缺包、格式或完整性失败时明确失败，不改用 latest、ACP Registry、旧 HTTPS、packaged 或其他环境。

候选复用现有 Host/客户端精确验证事实，只描述已实际验证的范围；未知、空记录或不匹配不授予 Steering，也不单独关闭已按契约协商成立的能力。Host 根据当前存活 ACP 连接声明、适用安全空闲契约及实际制品身份、版本、完整性判断 Steering，`agentInfo` 必须与实际启动制品一致。使用对端声明安全空闲契约的连接器须在确认实际后端原生注入接口并实现显式安全空闲请求后声明 `contractVersion=1`、`supported=true`、`hostOwnedIdle=true`，Host 同时要求三者；旧 Codex 声明、未知契约和上游包身份不能借精确证据授权。连接及后端进程变化后旧能力结果不能授权新进程；缺声明、缺契约或无法确认能力时仅关闭 Steering，普通会话独立成立时继续 Queue，初始化失败仍是连接失败。目录批准、交付成功、配置测试和真实连接分别记录。ACP Registry 仅可供发布维护者发现上游，不是 App 的替代更新入口。

本仓库前序差量按 `acp-steering-9529e590d06f` 的冻结「连接层以 ACP 为唯一协议并按协商结果启用能力」「按协商能力引导队列消息」对齐。精确版本证据退出 Steering 能力授权；安装、目录、发布的材料与适用证据复核继续由下述既有边界负责。本次文本对齐不表示本 Change 的 Core Definition 已经受管修订或确认，也不表示 Current 已推广。

## Host 检查与界面

- 启动后异步检查；运行期间按注入间隔检查，默认 21600 秒。所需 Node/运行时观测未就绪时保留未检查并在条件具备后继续，不提前跳过 Current 生命周期要求。
- 进入 Settings 时没有结果或已过期则刷新；Human 可主动检查。相同有效配置与客户端基础上的重叠请求由 Host 合并，定时器不会随页面重复挂载。
- 共用一次目录获取，再按 Agent 形成候选与错误；下载目录失败可影响两者的检查，但某 Agent 安装忙碌或条目问题不能改写另一 Agent 的安装/连接事实。
- 结果仅需在 Host 本次运行期间存活。关闭页面不丢失；重启后读取既有已提交安装并重新检查，不新增持久化检查任务、自动队列或定时任务框架。
- 客户端、Node、环境或检查基础变化后使相关旧结果过期，晚到响应不能覆盖当前事实；复用最近 owner 的现有 revision/操作隔离，不新增全局代际权威。
- 检查只获取数据及现有运行时观测，不安装 Connector、不登录、不启动会话、不发送 Prompt。检查失败保持具体错误，不能显示成“暂无更新”；旧候选仅可作为过期信息，安装前必须重新确认。

| 用户情况 | 同一 Host 投影及动作 |
| --- | --- |
| 缺少组件，检查尚未完成 | 保留未安装与正在检查/检查失败，不能安装未确认目标；按依赖事实提供准备或重试 |
| 缺少组件，已有有效候选 | 显示目标版本，点击安装即确认该目标 |
| 已发现更高有效版本 | 当前版本 → 目标版本、更新说明、更新按钮；不影响正常连接 |
| 成功检查且没有更高版本 | 暂无可用更新、检查更新；不把旧目录引导成降级 |
| 检查/安装失败或材料被占用 | 对应 Agent 的具体原因与显式重试；已有 Turn 继续 |

Settings、首次引导和连接失败入口共用结果。删除来源输入、来源记忆展示、packaged 按钮及额外候选选择步骤；技术来源与精确目录版本只在只读诊断详情中展示。打开诊断详情不额外发起检查，Settings 的过期刷新由上述 Host 检查规则拥有。

## 按条目复核与安装恢复

Human 确认的是界面已显示的目标。UI 只回传 Host 给出的最小确认依据，Host 从自身结果取得完整候选并核对，不允许调用方改写包、版本、来源或支持结论。

安装前及 staging 完成后的原子提交前均重新读取当前 stable 目录，以完整的所选 Agent 条目、当前所选客户端身份、Registry、精确 Connector 制品及适用证据复核。条目含入口、版本、SRI、上游、更新说明与支持记录；变化、撤回或无法核验均拒绝并要求重新检查。检查基础的 Node 变化也须重新解析和确认执行基础。

全目录版本、SRI、内容摘要继续用于安全读取及审计，但不作为跨 Agent 失效门禁。若新目录只有另一 Agent 条目变化，而所选条目与本地基础相同，则允许继续原精确候选；不会自动改装另一版本。安装记录保留真实获取及复核依据，不改写旧审计信息。

继续使用现有按 Agent 的安装路径、受管进程超时、ignore-scripts、staging、占用检测和原子提交。替换材料被 Session/Turn 使用时明确拒绝，待结算后显式重试；不停止 Turn，不热替换，不排队自动执行。提交前失败保留旧安装；提交后重启读取新安装，不能把失败响应推断成已回滚。安装成功仅确认交付，随后按已有规则重新验证受影响的配置/协议与连接。

## 旧入口与持久事实

旧来源参数、来源选择/记忆读取与写入、packaged bootstrap、mutable catalog 运行入口及前端候选权威必须先退出，再接通新流程；不得留兼容别名、双轨或隐式回退。App 可保留受支持 Agent/包身份的静态声明，但不得再以其附带目标版本形成候选。

旧 `support-sources` 快照不读取为配置、不自动转换为新来源，原文件可作为退出后的历史材料保留。既有安装、`support.json` 和审计字段继续以其原格式、原值读取为历史交付事实，不能追写成新官方 npm 目录身份。历史安装有效时仍可使用。

本轮不改持久格式。实施若需在已安装记录增加新的目录身份，必须先在该 owner 定义版本及真实旧格式读取/转换，按 Current `storage-compatibility` 登记并验证；不得将旧 `source` 或整目录摘要重新解释成新条目身份。运行期检查快照本身不持久化。

## 发布与权限

使用现有个人 npm 账号管理 `sdable` Organization，组织承载 `@sdable` scope；仓库只记录公开包名、Registry、public 访问级别、标签和发布职责。组织成员、包权限和 Trusted Publisher 绑定由 npm 平台拥有。采用该归属方案不等于实际发布权限或包可获取已经验证。

发布顺序为：准备/验证精确 Connector → Codex 发布或 Claude 核对上游原包 → 从目标 Registry 回读并验证实际安装与声明的兼容范围 → 生成新版本目录 → 用非 stable 标签上传 → 回读验证目录及引用材料 → 推进 stable → 回读确认标签指向。复用既有发布单元编排，为目录数据包登记独立版本和实际输入；不要求 App 同步发版，也不把上游 Claude 变成 SDable 发布单元。

稳定标签更新前任何失败都不推进；标签更新请求结果未知时先从 npm 回读，不盲目覆盖或声称旧标签一定未变。目录内容更正也发布新版本；不覆盖已发布版本。退回旧目录只会改变后续发现，不隐式降级已有安装；所选条目被撤回则旧候选不得继续安装。

本轮不配置账号、Token、CI 或发布命令；源码、凭据权限、远端回读、真实原生及 Agent 结果分别验收。详见 [发布差量](specs/release-verification/spec.md)、[coverage](coverage.md) 和 [tasks](tasks.md)。
