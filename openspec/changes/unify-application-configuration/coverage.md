# Scenario coverage 与证据边界

状态：Proposed，已有分层实施证据；本次 init 整合的执行结果单列于 [合并记录](init-integration.md)。除显式注明整合结果外，本表通过记录属于此前分支，不能据此推断整合候选通过。表中保留完整验收要求，并逐行记录本轮已经执行的层级与尚缺证据；部分测试通过不表示该 Scenario 的全部验收完成。统一 Catalog 新增 `application-configuration` 工程 Definition（release-artifact），实际执行配置/上下文/本机准备/冻结材料与浏览器测试；Proposed 场景尚未冒充 Current 产品绑定，完整 Core/Host、原生、Agent 和发布结果分别记录。

## 本 Change 的完整映射

| Capability | Requirement | Scenario | 生产者 → 消费者 | 最小验收与证据层 | 本轮实际证据与缺口 |
| --- | --- | --- | --- | --- | --- |
| agent-connection | 连接组件交付使用注入的目录包与同一包源 | 生产使用固定官方 npm 目录 | profile → Host 目录 owner | 固定官方 Registry、目录包与 stable 标签；拒绝普通来源输入、旧记忆和 packaged 回退。 | 合并记录验证统一配置与目录路径；原有来源选择结果不再适用，真实生产 App/Agent 未验。 |
| agent-connection | 连接组件交付使用注入的目录包与同一包源 | 测试目录与历史记录隔离 | test profile → 本机 Registry；历史 support reader | 从本机同名数据包读取；旧 HTTPS 来源快照与已安装支持记录原字节保留，不授权新安装。 | S1、S2 改由同一真实 Registry fixture 验证；以合并记录为本次结果，原生历史重开未验。 |
| agent-connection | 连接组件交付使用注入的目录包与同一包源 | 检查安装与依赖使用同一 Registry | Host 目录候选 → 共享 npm 操作 → 安装 owner | 目录与包元数据、归档和依赖使用同一 Registry；拒绝重定向；按 Agent 精确复核及失败恢复。 | 原分支 P/N 证明共享安装边界；本次新增数据目录读取与安装联合验证见合并记录。原 npm 10/11 bundle 与 P8 结果仅归属原执行材料。 |
| agent-connection | 连接组件交付使用注入的目录包与同一包源 | 本机 Registry 缺少包或依赖 | 本机 Registry → 安装/真实 Agent | 缺依赖拒绝无远端代理；补齐后显式重试，真实 Agent 连接、工具、权限、Turn、重连分别验收。 | 本次真实本机准备和缺依赖拒绝/恢复结果见合并记录；真实 Agent 全流程未验。 |
| app-update | App 更新由 Host 下载并验证 | 下载签名更新 | Human 下载 → Host updater | 真实签名更新包下载、字节进度及校验；继续执行原安装门禁。 | C5、R2 配置装配及 U3 真实 SDK 签名下载 fixture 通过；真实签名 App 下载未验。 |
| app-update | App 更新由 Host 下载并验证 | 下载或签名失败 | updater → 失败投影 | 下载超时/错误签名拒绝，App 保持运行且可显式重试。 | U2 错误投影、U3 真实 SDK 下载超时/验签/重定向拒绝/重试 fixture 通过；原生 App 更新未验。 |
| app-update | App 更新由 Host 下载并验证 | 构建明确禁用更新 | enabled=false → Host/UI | 无网络请求且明确禁用，不伪装 current；前端动作与 Host 准入一致。 | H3、U1、UI3 通过，Host 准入与界面一致。 |
| app-update | App 更新由 Host 下载并验证 | 本机更新使用同一配置和验签 | test 更新清单 → Tauri updater | 真实回环签名更新，记录材料地址、超时、停止/持久化/重启结果。 | C5、R2 配置及 U3 回环 SDK 签名下载 fixture 通过；真实 App 候选、安装与重启未验。 |
| application-configuration | 配置契约按领域定义并保持作用域 | 用户修改可变设置 | 配置访问 → 既有可变设置 owner | 复用设置保存/重开验证，应用配置不改写数据库或历史事实。 | 原 owner 未迁移；保存/原生重开未专项执行。旧 Settings 浏览器失败已作基线对比。 |
| application-configuration | 配置解析与消费者装配分离 | 相同声明输入产生相同有效配置 | 声明输入/领域校验 → 有效配置 | 同环境及材料多次解析结果一致；改变 cwd/无关变量和服务状态不改变结果，无业务副作用。 | C2 通过等价输入、cwd 和无关变量组合。 |
| application-configuration | 配置解析与消费者装配分离 | 启用消费者前发现必要配置缺失 | 构建解析/Host 解码 → 消费者装配 | 缺项/无效固化材料分别拒绝且消费者未启用；显式禁用的条件必填正确处理，修正重建可重试。 | C4、C6、C7、H2、B3 通过拒绝/修正后重试。 |
| application-configuration | 配置解析与消费者装配分离 | 配置类型范围或来源无效 | 输入契约 → 配置错误 | 未知字段、类型、时限边界、源限制；失败无完成产物，修正可重试。 | C6、C7、H2、H4、P3 通过类型、时限、来源边界拒绝。 |
| application-configuration | 消费者只依赖所属类型化配置 | 消费者取得应用配置分组 | 解析器 → Host 构造 → 领域消费者 | 邻近契约测试证明仅收所属分组、同源注入、无私有默认；构建期类型检查与替换后旧入口检查。 | H1、B2、R2 与类型检查通过；原生最终 App 注入待验。 |
| application-configuration | 消费者只依赖所属类型化配置 | 替换受支持的配置输入 | 输入适配 → 类型化分组 → 同一消费者 | 用等价输入 fixture 替换读取适配，保持消费者与接口不变，结果一致；非法输入仍在共同边界拒绝，不预建通用 provider。 | C2 通过等价输入适配 fixture，消费者 API 不变。 |
| application-configuration | 配置诊断保留来源且不泄漏秘密 | 配置材料包含秘密或无法读取 | 公开材料输入 → 生成器 | 坏公钥、误填私钥/令牌拒绝与脱敏；成品非秘密投影检查。 | C6、C7、H1、H2 拒绝/脱敏通过；最终 App 秘密扫描未验。 |
| application-configuration | 构建入口显式选择并传递环境 | 最外层未指定环境 | 根/产品命令 → 子步骤 | 参数与入口测试覆盖默认 test；原生产入口各自留有接线证据。 | C1、B1、B4 通过默认 test 与下游参数剥离。 |
| application-configuration | 构建入口显式选择并传递环境 | 生产环境经过嵌套构建 | 外层解析 → 子构建/原生/清单 | 嵌套构建检查最终 production；缺父上下文拒绝，不读旧生成物。 | B3、B5 通过上下文继承/复制路径；最终 production App 尚缺。 |
| application-configuration | 构建入口显式选择并传递环境 | 环境参数无效或冲突 | 命令参数 → 解析器 | 表驱动邻近单测覆盖缺值、非法值、冲突及修正后重试。 | C1、B1、B3 通过缺值、非法值和冲突拒绝。 |
| application-configuration | 构建入口显式选择并传递环境 | 外部模式变量与所选环境不同 | 进程环境 → 构建入口 | 组合测试 CI、NODE_ENV、debug/release 与所选环境不互相覆盖。 | C2、B1、B4 通过 CI/NODE_ENV 与父上下文隔离。 |
| application-configuration | 配置输入按声明顺序分层合并 | test 应用本机覆盖 | defaults/profile/local → 解析器 | 覆盖顺序、对象/数组、路径基准、允许字段；不同 cwd 结果相同。 | C3、C2、C6 通过顺序、路径和允许字段；现有契约无数组字段，不虚报数组执行。 |
| application-configuration | 配置输入按声明顺序分层合并 | production 缺少必要配置 | 生产 profile → 构建校验 | 缺项时拒绝且不读 test.local；离线且配置合法时允许生成。 | C4、C5 通过；原 production preflight 的缺项拒绝已记录；本次固定官方 Registry，其他未确认生产输入仍使 production 不可构建。 |
| application-configuration | 应用消费固化的只读配置注入 | 原生应用脱离终端启动 | 嵌入配置 → Finder 启动 → Host | 真实原生 App 验证无终端变量/冲突旧变量/原配置文件不可达，不能用浏览器替代。 | H1、B5 仅解码/构建层通过；Finder/冲突旧变量/源文件不可达未验。 |
| application-configuration | 应用消费固化的只读配置注入 | 调整网络配置后重新构建 | 时限配置 → 下载与更新 owner | 邻近消费者测试验证新值、连接时限与完整响应读取总时限同源；原超时失败/重试保持。 | C6、H1 校验/解码以及 HT、U3 实际 TLS 连接、响应体与 SDK 下载总时限通过；修复后可显式重试。 |
| application-configuration | 构建输入记录有效配置 | 切换环境或修改同环境配置 | 有效输入 → build cache → 成品 | 沿既有缓存入口交替构建并修改值，核对真实嵌入结果与材料复用。 | C3、B5、B6、R1 通过摘要、缓存、环境隔离 fixture；最终 App 交替构建未验。 |
| application-configuration | 构建输入记录有效配置 | 构建中断后重新打包 | 既有构建 owner → 输出发布 | 中间生成失败/重试和环境隔离，不以目录存在证明完整。 | B6、R1 通过不完整材料、原子发布、并发和显式重试 fixture；B7 实际冻结 Host 编译与 sidecar 删除/恢复通过。 |
| application-settings | Settings 只读投影应用环境与有效来源 | 查看环境与组件来源 | Host 安全投影 → Settings | 浏览器验证只读注入配置、实际目录结果与历史安装事实区分，原生核对运行配置。 | 配置读取失败与重试保留；旧来源表单随 init 删除，当前目录/历史投影结果见合并记录，原生核对未验。 |
| application-settings | Settings 只读投影应用环境与有效来源 | 来源未知或更新禁用 | Host 状态 → 信息展示 | 未知不冒充可用，查看不触发副作用且字段脱敏。 | UI2、UI3、H3、U1 通过未知、禁用和无查看副作用。 |
| managed-component-delivery | Preview Bundle 本地测试来源 | 本地测试默认来源 | test 构建 → Preview Registry | 默认构建后真实本机 Catalog 安装及重开，保持签名验证。 | C3、P1、T1、V1 通过签名 fixture 安装/重开；官方材料原生路径未验。 |
| managed-component-delivery | Preview Bundle 本地测试来源 | 页面标识实际来源 | Host sourceKind → Settings | 浏览器投影覆盖 test/release/unknown；不当作原生来源证据。 | UI4、UI1 浏览器投影通过；不是原生来源证据。 |
| managed-component-delivery | Preview Bundle 本地测试来源 | 发布配置覆盖测试默认值 | production 构建 → Registry | 生产成品读取与旧变量冲突测试，缺项构建失败。 | C4、C5、B2、H1 配置/装配通过；真实 production 成品未验。 |
| managed-component-delivery | 来源种类显式声明且不静默回退 | 发布来源不可用 | 正式来源 → 组件 owner | 来源失败无 test/本地回退；旧安装继续可读，修复后显式重试。 | T2、T3、V1 通过拒绝、保留旧安装、显式重试；公开发布源故障未验。 |
| managed-component-delivery | 来源种类显式声明且不静默回退 | 显式启用测试来源 | test profile → 组件验证器 | 本机真实签名材料通过及错误签名/摘要拒绝，不禁用完整性检查。 | P1、T1、V1、V2、R3 通过真实签名算法与摘要 fixture；官方签名材料未验。 |
| managed-component-delivery | 来源种类显式声明且不静默回退 | 清单包含跨环境安装地址 | 清单生成/读取 → 实际下载 | 交叉环境材料地址拒绝；追溯 URL 原样保留，观察实际取包位置。 | T4、T3/V1、HT 通过起始地址与逐跳重定向拒绝、目标零请求、旧安装保留与修正重试；npm 数据目录使用共享 Registry 操作的无重定向策略。 |
| release-verification | 本机测试准备独立于应用启动 | 普通构建或启动应用 | 构建/原生启动 → 准备边界 | 行为观察证明不拉服务、不装组件；显式下载失败保留原安装。 | 正常 prepare:runtime 已运行，准备服务仅显式入口；原生启动行为未观察。 |
| release-verification | 本机测试准备独立于应用启动 | 本机材料不完整后恢复 | 显式准备 → 本机目录/Registry | 真实缺包/服务停止，检查无运行期远端代理；补齐后显式重试。 | P6–P8 通过真实 Verdaccio fixture 缺包/停止/重试、Tilt 实际打包后连续三次默认准备、稳定归档目标与旧目录保留、SRI 字节验证/恢复；第六项回归先失败后通过的独立记录见 verification，官方闭包未验。 |
| release-verification | 正式交付固定生产配置并分层验证 | 正式流水线生成产物 | CI → production 构建 → 最终产物 | 实际 CI 固定参数和最终配置核对；签名/上游追溯字段保持。 | 固定 production 工作流与 B2、R1–R3 fixture 已接线；真实 CI/签名/公证未运行。 |
| release-verification | 正式交付固定生产配置并分层验证 | 上传或回读失败 | 发布工具 → 版本化制品 → 索引 | 上传/回读失败不更新索引；真实远端成功后才发布新索引。 | 未执行真实远端上传、回读及索引替换，不能用本机测试替代。 |
| release-verification | 正式交付固定生产配置并分层验证 | 本地验证尚未覆盖真实交付 | 执行记录 → 验证结论 | 分层核对命令、结果与未执行范围；不从 fixture 推断原生/Agent/公开发布。 | 本表与 verification 按证据层记录；原生、真实 Agent、生产 CI、公开发布均未升格。 |

本次整合结果见 [合并记录](init-integration.md)；表内既有执行结果仅属于原分支。旧来源选择的结果不能证明新的 npm 目录流程。

## 配置架构重分组记录

此前配置架构修订保留原 35 个 Scenario 名称并新增三项架构场景，位置变化如下。这是该次重分组记录；本轮连接器来源场景的替换另列于下文。

| 原位置 | 本次归属 | 保留范围 |
| --- | --- | --- |
| 应用配置按责任集中定义并保持作用域 | 配置契约按领域定义并保持作用域；消费者只依赖所属类型化配置 | 可变设置与分组注入两个原场景 |
| 配置由唯一解析器合并校验 | 配置输入按声明顺序分层合并；配置解析与消费者装配分离 | 本机覆盖、生产缺项、非法类型/范围/来源三个原场景 |
| 应用消费固化的只读配置注入 | 同名生效周期条款；配置诊断保留来源且不泄漏秘密 | 原生启动、重建时限、公开材料/秘密三个原场景 |
| application-configuration / 本机测试准备独立于应用启动 | release-verification / 同名 Requirement | 普通构建/启动与材料失败恢复两个原场景 |
| 新增 | 解析与装配分离；窄类型消费 | 相同声明输入、启用前拒绝、输入适配隔离三个场景 |

本次合计 6 个 capability、15 个 Requirement、38 个 Scenario。原有其他场景位置不变；这些数量表示完整 Spec 映射；是否完成验收以每行证据与缺口为准。

## 保持的既有契约

- `managed-component-delivery` 的签名、大小/摘要、协议/平台、原子发布与已安装材料读取继续由原 owner 验证；卸载已提交后的清理由其专属 active Change 承担，本 Change 不改写。
- `app-update` 的全部停止、持久化、连接关闭、安装与重启 Scenario 保留，复用既有测试；真正更新验证单独运行。
- `agent-connection` 的精确候选、两次复核、兼容性未知、在途占用、按 Agent 隔离及真实协议验证复用 [Connector coverage](../bind-codex-connector-to-sdable-release/coverage.md)。本次替换两个旧来源 Scenario 并适配邻近 Host 测试，真实 Agent 和正式来源仍待验。
- `application-settings` 的已有配置恢复、局部失败与原有导航归属不变；用户设置不迁移到构建配置。

## 执行要求

1. Spec 阶段执行本 Change 及受影响 active Change 的严格校验，逐项检查 delta、coverage、完整 MODIFIED 场景与内部链接。
2. 实现后在统一 Catalog 登记真实最小测试，运行必要类型/构建及受影响实现测试；产品 Scenario 与工程策略分开，不能把计划或源码搜索当成测试执行。
3. 本机准备、原生 Finder 启动、实际下载、历史重开、真实 Agent、生产 CI 与远端回读分别保留命令、材料和结果。Agent 至少包括精确 Host/客户端/Connector、连接、受控工具、权限、Turn 和重连。
4. 测试元数据的“有测试/可执行”不是本轮通过记录；已有无关失败或 coverage 缺口原样记录，不修改断言或登记假通过来收束本 Change。

实际文档检查及仓库 coverage 基线见 [验证记录](verification.md)；实现任务仍见 [tasks](tasks.md)。

## 实际测试索引

以下简称仅为本表的可追踪引用，不新增 Test Definition 或第二份行为权威。Node/浏览器批、Host 定向批与独立 Host 补验的执行记录见 [verification](verification.md)。

| 简称 | 文件与测试名称 |
| --- | --- |
| C1–C7 | [配置生产测试](../../../tooling/build/src/application-configuration.test.ts)：依次为 outer environment selection、equivalent input adapter、test local override、production missing input、offline valid production、structure/secrets/timeouts、unreadable public material；完整名称在源码。 |
| B1–B6 | [构建上下文测试](../../../tooling/build/src/application-build-context.test.ts)：environment selection、Tauri and artifact adapters、nested build steps、explicitly empty parent、copied build contexts、producer publishes isolated complete contexts。 |
| B7 | [独立冻结 Host 编译与恢复记录](verification.md)：单独 Host Definition 准备 bundle，独立冻结源码编译，sidecar 缺失失败与重建恢复；实际 agent_connectors owner 19 项通过，live 用例未执行。 |
| P1–P3、P5、P6 | [本机准备测试](../../../tooling/build/src/prepare-local-delivery.test.ts)：component preparation、runtime dependency lock、Registry subdirectory boundaries、shared npm CLI、actual no-uplink Verdaccio closure。旧 P4 的全部版本 metadata 遍历已删除，其实际来源保证由 N3 和 P5 验证。 |
| P7、P8 | [Tilt 默认准备输入](../../../tooling/build/src/prepare-local-delivery.test.ts)：Tilt staging output is the no-override local preparation input；[归档字节完整性](../../../tooling/build/src/prepare-local-delivery-registry.test.ts)：prepared npm dependency verifies original SHA-1 lock bytes despite SHA-512 pack output and recovers after repair。 |
| H1–H4 | [Host 解码测试](../../../apps/desktop/host/src/application_configuration/tests.rs)：generated_snapshot_decodes_and_projection_excludes_private_material、missing_unknown_and_invalid_material_fail_once_without_input_echo、disabled_updates_decode_without_conditional_fields_and_stay_explicit、network_sources_share_the_producer_loopback_boundary。 |
| S1、S2 | [历史支持记录与目录验证](../../../apps/desktop/host/src/agent_connectors/candidates/tests.rs)、[共享数据目录](../../../apps/desktop/host/src/agent_connectors/npm_directory/tests.rs)：历史字节保留、安全数据归档与条目隔离。旧来源选择测试已随 init 替换。 |
| N1、N2 | [Host npm 边界测试](../../../apps/desktop/host/src/agent_connectors/npm/tests.rs)：shared_registry_operation_rejects_direct_dependencies_before_resolution_and_allows_explicit_retry、distribution_probe_stays_in_exact_registry_origin_and_directory_and_refuses_redirects。 |
| N3 | [共享 Registry 实际请求测试](../../../apps/desktop/sidecars/npm/registry-operation.test.ts)：Registry operations reject redirects and direct sources, resolve aliases offline, fetch only selected tarballs and recover explicitly。 |
| I1 | [精确候选测试](../../../apps/desktop/host/src/agent_connectors/candidates/tests.rs)：exact_candidate_recheck_and_busy_publish_keep_prior_material。 |
| T1–T4 | [Tilt 测试](../../../apps/desktop/host/src/managed_tilt/tests.rs)：signed_asset_installs_reopens_reuses_and_uninstalls_without_app_resources、release_source_does_not_fall_back_and_signature_binds_notices、upstream_version_change_keeps_old_asset_and_recovers_by_explicit_retry、shared_catalog_resolution_rejects_cross_environment_artifact_urls。 |
| V1、V2 | [Preview delivery 测试](../../../quality/cases/rust/desktop/preview_bundle/delivery/tests.rs) 的 signed_catalog_controls_candidate_refresh_upgrade_and_uninstall；[Preview 测试](../../../apps/desktop/host/src/preview_bundle/tests.rs) 的 invalid_signature_is_rejected_before_installation。 |
| R1–R3 | [发布打包测试](../../../quality/cases/scripts/release-packaging.test.ts)：Preview archives use each product version and signed material, with independent cache；App update overlay comes from the selected validated configuration；Preview release catalog verifies with the selected configuration public key。 |
| HT | [HTTP 策略测试](../../../apps/desktop/host/src/application_http/tests.rs) 与 [组件传输测试](../../../apps/desktop/host/src/managed_component_delivery/tests.rs)：生产 TLS 重定向边界、成熟客户端跳数限制、响应体大小、初始来源拒绝、连接/总时限及显式重试。 |
| U3 | [Updater SDK 实际请求测试](../../../apps/desktop/host/src/commands/app_update/http_tests.rs)：sdk_hook_guards_check_and_signed_download_redirects_and_preserves_retry_and_timeout。 |
| U1、U2 | [Updater 测试](../../../apps/desktop/host/src/commands/app_update/tests.rs)：disabled_update_rejects_actions_without_changing_owner_state、update_failure_keeps_one_identity_in_status_and_command_response。 |
| UI1、UI2 | [配置浏览器测试](../../../quality/cases/preview/application-configuration.spec.ts)：test/production shows the Host configuration without probing or offering mutations；an unresolved projection stays unknown and a failed read remains visible。 |
| UI3 | [Updater 浏览器测试](../../../quality/cases/preview/app-update.spec.ts)：a disabled updater explains the configuration and offers no update action。 |
| UI4 | [Settings 浏览器测试](../../../quality/cases/preview/settings-closeout.spec.ts)：test source projection controls the local marker independently of catalog URI。 |
| UI5 | [Connector 浏览器测试](../../../quality/cases/preview/agent-connection-layers.spec.ts)：Host target survives switching Agent and closing/reopening Settings without source choice、first setup confirms only the displayed Host token；复用 Host 候选，旧来源表单退出。 |

新 [Catalog Definition](../../../quality/catalog/definitions.json) 运行 C、B、P、[冻结配置测试](../../../quality/runner/application-build.test.ts)、配置/更新/精确候选浏览器测试，首轮共 33 项通过；新增共享 Registry 回归后为 34 项；原分支六项修复后为 41 项（23 Node、18 浏览器），原执行记录见 verification；本次旧来源表单用例退出后的测试数量与结果另见合并记录。它绑定既有 release-artifact 工程政策；完整 Host 测试仍走既有 core Definition 的命令，不为避免其前序失败另建全套入口。原有 36 项 Current coverage 待维护原样保留。
