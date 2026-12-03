# Scenario coverage 与证据边界

状态：Proposed，2026-10-08。本表逐项映射当前 delta，表格保留逐 Scenario 验收范围；下方另记实际执行结果，不是 Current 测试绑定。复用最小行为测试，不要求每行各建一个测试。已执行的旧路径结果及保留失败见 [验证记录](verification.md)。

| Capability | Requirement | Scenario | 生产者 → 消费者 | 最小验收与证据层 |
| --- | --- | --- | --- | --- |
| agent-connection | 唯一下一步动作由分层事实推导 | 无可用运行时时不提供登录 | 运行时事实 → 唯一动作 | 保留 Current 分层优先级的既有测试。 |
| agent-connection | 唯一下一步动作由分层事实推导 | 安装层未就绪时不提供连接 | 安装事实/检查状态 → 生命周期投影 | 覆盖新用户尚未检查、检查失败及有效候选出现；浏览器与 Host 分层验证。 |
| agent-connection | 唯一下一步动作由分层事实推导 | 连接组件存在更新版本 | 有效候选 → 维护投影 | 更高候选出现时已连接状态及新 Turn 准入不变。 |
| agent-connection | 唯一下一步动作由分层事实推导 | 目录检查期间保留连接与认证动作 | Host/手动检查 → 共享 action hook → Settings/Guide/Notice | agent-connection-layers/notice 浏览器测试覆盖自动与未完成手动检查期间的连接、认证实际回调；安装仍拒绝冲突操作。 |
| agent-connection | 唯一下一步动作由分层事实推导 | 受管连接器连接失败时可达更新 | 连接失败 → Host 检查结果/显式维护 | 无 App 更新也能从失败入口发现候选；不把未知解释为不兼容。 |
| agent-connection | 唯一下一步动作由分层事实推导 | 组件版本与针对它的维护动作同处 | Agent 身份 → UI | 复用 Current 场景；Settings 与 Guide 投影一致。 |
| agent-connection | 唯一下一步动作由分层事实推导 | 客户端更新后确认协议不兼容 | 实际客户端/协议检查 → 准入 | 真实客户端变化、失败、维护后再连接；在途 Turn 独立验证。 |
| agent-connection | 连接组件维护按 Agent 隔离并先探测更新 | 安装中切换 Agent | 安装事件 → 按 Agent UI | Codex/Claude 双向切换且关闭重开，不串进度和错误。 |
| agent-connection | 连接组件维护按 Agent 隔离并先探测更新 | 探测未发现更新或失败 | 目录读取 → 检查结果 | 无更高版本、离线、缺 stable、错误格式/摘要与恢复；失败不伪装无更新。 |
| agent-connection | 连接组件维护按 Agent 隔离并先探测更新 | 探测确认更新后升级 | Human 目标确认 → Host 安装 | 真实生产者/安装者成功及失败；旧界面目标和调用方篡改候选被拒绝。 |
| agent-connection | 连接组件维护按 Agent 隔离并先探测更新 | 候选在安装前发生变化 | 两次读取 → 候选复核 | 在两处边界分别注入条目/客户端/材料变化与来源失败；旧安装不变。 |
| agent-connection | 连接组件维护按 Agent 隔离并先探测更新 | 共享目录只更新另一 Agent | 共享目录新版本 → 所选条目复核 | Codex 选中而 Claude 更新及反向路径；同时证明自身条目变化仍拒绝。 |
| agent-connection | 连接组件维护按 Agent 隔离并先探测更新 | 在途 Turn 占用安装材料 | 实际占用 → 维护准入 | 既有占用 owner 的真实路径；忙碌/结算/重试与另一 Agent 隔离。 |
| agent-connection | 连接组件维护按 Agent 隔离并先探测更新 | 安装中断后重新读取 | 原子安装 → 重启读取 | 故障注入及重开，旧安装字节/身份保留。 |
| agent-connection | 连接组件维护按 Agent 隔离并先探测更新 | 安装提交后重启 | 已提交身份 → 重启读取 | 在提交后中断，证明新安装唯一且交付不冒充连接。 |
| agent-connection | 受管连接组件独立发布并保留兼容事实 | App 未更新时获得 Connector 兼容修复 | 独立目录发布 → Host | App 不变的真实 Codex/Claude 更新路径；多 App 结论不由单次测试外推。 |
| agent-connection | 受管连接组件独立发布并保留兼容事实 | 相同上游版本的 SDable 构建修订 | 固定上游/补丁 → 派生制品 | 打包与 Registry 精确回读；保留许可证和出处。 |
| agent-connection | 受管连接组件独立发布并保留兼容事实 | 官方目录不能替换派生包身份 | 远端条目 → 既有包身份约束 | 派生/上游交换、未知 Agent、错误包及完整性反例。 |
| agent-connection | 受管连接组件独立发布并保留兼容事实 | 安装成功但实际兼容性未验证 | 安装 → 配置/连接投影 | 真实安装后分别记录连接、工具、权限、Turn 与重连。 |
| agent-connection | 受管连接组件独立发布并保留兼容事实 | 精确验证证据才声明 Connector 能力 | 当前 ACP/安全契约/实际材料 → 能力；精确证据 → 验证范围与审计 | 保留历史 Scenario 标题，按新正文验收：同一有效制品与契约下，Host/client 版本变化或证据 null、空、不匹配不单独关闭 Steering，且不冒称已验证；上游冒名、制品身份/完整性或 agentInfo 不符、缺声明、缺契约、未知契约版本与旧 Codex 声明仍不能授权，不回退证据矩阵。对端声明契约须同时满足 contractVersion=1、supported=true、hostOwnedIdle=true；普通会话独立成立时缺 Steering 仍可 Queue，初始化失败仍拒绝连接。断连/后端替换后的旧能力不得授权新进程。实际 Connector 的注入、空闲和未知结果验证沿用当前 Change coverage；新规则尚无本次执行证据，历史通过不替代。 |
| agent-connection | 受管连接组件独立发布并保留兼容事实 | 安装或发布前客户端与支持证据变化 | 运行期身份/证据 → 提交复核 | 真实生产者到提交消费者；可执行路径/版本及证据变化两处复核。 |
| agent-connection | 官方连接器目录作为 npm 数据包消费 | 首次使用从官方 npm 目录发现候选 | 环境配置/Registry → Host → 首次引导 | 两 Agent 零来源配置；真实目录归档及最小浏览器入口。 |
| agent-connection | 官方连接器目录作为 npm 数据包消费 | 目录归档只作为数据读取 | 目录 tarball → 数据 reader | 有效数据包与错名/错版/损坏/脚本/依赖/非法路径反例；无安装副作用。 |
| agent-connection | 官方连接器目录作为 npm 数据包消费 | 目录变化不隐式降级已安装组件 | stable/条目变化 → 版本比较 | 稳定指针回退、条目撤回和无安装三类结果，不自动降级。 |
| agent-connection | 官方连接器目录作为 npm 数据包消费 | 旧来源配置不再参与选择 | 旧文件/命令 → 新流程/历史读取 | 旧 UI、命令、参数、选择与回退零残留；历史文件字节和安装读取独立验证。 |
| agent-connection | 连接器检查由 Host 自动执行并统一投影 | 启动和定期检查只发现更新 | Host 启动/调度 → 检查/投影 | 可控时钟 owner 测试及原生启动；依赖未就绪后恢复，无安装/模型调用。 |
| agent-connection | 连接器检查由 Host 自动执行并统一投影 | 取消退出后恢复定期检查 | ExitCoordinator 准入 → Connector 定时循环 → 检查分发 | agent_connector_updates 邻近可控时钟测试执行真实循环及退出待决、失败、取消恢复；原生退出交互证据另记。 |
| agent-connection | 连接器检查由 Host 自动执行并统一投影 | 设置结果过期和手动检查 | Settings/手动动作 → 同一检查入口 | 新鲜/过期/手动组合；浏览器只投影不调度。 |
| agent-connection | 连接器检查由 Host 自动执行并统一投影 | 重复检查与过期响应 | 并发请求/基础变化 → Host 操作隔离 | 延迟成功/失败、身份变更、跨 Agent 操作；复用现有 revision 边界。 |
| agent-connection | 连接器检查由 Host 自动执行并统一投影 | 设置引导和失败入口共享检查结果 | Host 快照/事件 → 所有界面 → 确认 | 最小浏览器交互覆盖切换/关页/引导/失败入口及旧目标拒绝。 |
| agent-connection | 连接器检查由 Host 自动执行并统一投影 | 重启后重新检查而不重放安装 | 安装记录/Host 重建 → 检查 | 原生重开证据与失败恢复；运行期状态不伪装持久任务。 |
| release-verification | 连接器稳定目录仅在精确制品验证后推进 | 验证上游原包并更新目录 | Registry 精确制品 → Host → 目录准备 | 生产安装器校验归档与入口，复用真实 Codex CLI、Codex App、Claude CLI Turn；完整产品能力继续按各自场景验收。 |
| release-verification | 连接器稳定目录仅在精确制品验证后推进 | 首发目录准备与公开发布使用同一归档 | 发布 CLI → 真实验证 → 本地归档及 SRI → 受审归档复核 | 生产 `catalog-prepare` 验证成功才写本地包；归档不一致或兼容失败时发布测试证明无 Registry 写入。 |
| release-verification | 连接器稳定目录仅在精确制品验证后推进 | 目录内容改变使用新的独立版本 | 条目变更 → 独立目录制品 | 目录仅数据、输入闭包、唯一版本和两 Agent 条目保留。 |
| release-verification | 连接器稳定目录仅在精确制品验证后推进 | 制品或目录验证失败不推进 stable | 发布各阶段 → 稳定指针 | 精确阶段失败与显式重试；远端回读、原生和 Agent 证据分层。 |
| release-verification | 连接器稳定目录仅在精确制品验证后推进 | stable 更新结果未知后核对 | 标签操作/回读 → 发布结果 | 模拟请求成功响应丢失与未成功；实际指针决定恢复，结果未知不冒充旧指针保留。 |

## 本轮替换及保留

- 按 `acp-steering-9529e590d06f` 的两个冻结 Requirement 对齐仓库前序差量：精确版本证据退出 Steering 授权，保留「精确验证证据才声明 Connector 能力」标题及其证据真实性责任；安装/目录/发布复核不变。本次未确认本 Change 的 Core Definition，未推广 Current；下方历史执行记录不证明新规则通过。
- 2026-10-17：Codex 派生身份与显式安全空闲扩展已移入 Current `agent-conversation`「按协商能力引导队列消息」，本表移除该已推广的独立 Scenario；其余目录与发布差量继续 Proposed。精确原生材料及保留失败见推广验证。
- 完整保留 Current 两个 MODIFIED Requirement 的八个 Scenario；自动检查新增于 Proposed，Human 显式安装与分层生命周期不变。
- 撤销原 Proposed「按 Agent 显式探测 HTTPS 支持来源」「空来源复用同一 Agent 的来源并隔离 packaged bootstrap」。由「首次使用从官方 npm 目录发现候选」「旧来源配置不再参与选择」及 [配置 coverage](../unify-application-configuration/coverage.md) 的环境注入场景替代，不登记为已实现。
- 修订原「候选在安装前发生变化」「安装或发布前客户端与支持证据变化」的整体目录门禁，仅核对所选条目及适用基础；新增另一 Agent 变化的双向验收。
- 原有安装、真实 Agent、来源输入与 packaged 的通过记录只证明当时版本和行为；新的 npm 数据目录、自动检查及新投影没有运行证据。

## 执行与收口

1. Spec 阶段检查 strict、逐 Scenario 三元组、完整 MODIFIED Requirement、关联 Change 一致性与内部链接；Current 和 Catalog bindings 保持原样。
2. 实现后在统一 Catalog 运行必要类型/构建、Host owner 和最小 UI 场景。目录原始字节、所选条目、Registry/SRI、客户端及已安装记录分别校验；表中假设必须由真实生产者到消费者证明。
3. 原生 App 验证启动、自动发现、显式维护、占用、中断重开及去掉旧入口；浏览器不能代替原生。
4. Codex 与 Claude 分别验证精确 Host/客户端/Connector、连接、受控工具、权限、Turn 完成及重连；客户端版本或 App 版本矩阵未执行部分保持未知。
5. npm 权限、真实公开版本/目录、stable 指向及实际下载单独记录；来源记忆和历史安装字节保留单独验证。源码、fixture 和文档通过不能推断 Release、Ready 或 Human Accept。

## 2026-10-07 实施证据映射（Proposed）

| 实施边界 | 实际执行证明 | 结果与限制 |
| --- | --- | --- |
| 目录 Schema3 / 制品身份 / 同 Registry | 邻近 npm_directory 3 项、application-configuration 与 connector-catalog Node tests，经现有 release-framework Definition | reader/配置/真实 CLI pack readback 通过；publish 的真实兼容 owner 未接通，生产读取未成立 |
| 重叠合并 / 过期隔离 / 完整条目复核 / installing 占用 | updates 邻近 4 项与 candidates 的 exact_candidate_recheck_and_busy_publish_keep_prior_material | Connector 定向 22/22 通过；另一 Agent 改变可继续，自身完整 entry/basis 改变拒绝；结构化错误 producer→owner→CommandError 保持身份 |
| 固定 entry / 原子失败 / 历史来源值 | 邻近 candidates 和保留的 quality Rust Connector tests | 22/22 通过；真实旧格式 support/source 快照不写回，不作为新候选来源 |
| Codex/Claude 精确交付与重新读取 | live_codex_candidate_install_and_reopen / live_claude_candidate_install_and_reopen | 本机无代理 Registry 真安装 2/2 通过；不是模型、权限、重连或原生证明 |
| Settings / Guide / 失败入口共享 Host 状态 | agent-connection-layers.spec.ts、agent-connection-notice.spec.ts | 34/34 通过；切 Agent、关闭重开、检查/安装进度、失败再检查 token 确认 |
| Settings 补充关闭路径 | settings-closeout.spec.ts 四个针对用例 | 2 通过；2 旧历史 toast 自动关闭断言失败，保留未隐藏 |

Current coverage 只由既有 Catalog 读取，实际 `coverage` 命令 exit 0；没有为上述 Proposed 差量创建 Current 通过绑定。完整范围、具体回执及尚未验证层见 [verification](verification.md)。

最终既有 Catalog codex-live/claude-live 2 Definitions passed：实际各1个首 Turn 测试，Codex另严格一次受控echo工具；精确entry身份与artifactDigest见verification。不扩展为权限、重连、原生或完整兼容验证。配置Host embedded_contract 测试补验1/1通过。Registry关闭累计168个未准备名称请求，均404、不代理；成功安装闭包不证明零缺失完整本机环境验收。

## 2026-10-08 P2 修复证据映射（Proposed）

- 「目录检查期间保留连接与认证动作」由 layers/notice 新增 4 个用例证明实际回调可达，同时保持安装互斥；两文件合计 38/38 passed。
- 「取消退出后恢复定期检查」由邻近 `periodic_checks_resume_after_cancelled_or_failed_exit_and_update` 执行真实生产循环与 ExitCoordinator，1/1 passed；既有 Connector owner 22/22 passed，2 项 live ignored。
- 本 delta 的 36 个 Scenario 与表格 36 行一一对应，两个 MODIFIED Requirement 保留 Current 8/8 个 Scenario；未新增 Current 绑定。
- 本轮 Catalog 7 个基础 Definition passed，Core 仍为相同 22 项失败；Toast 仍为 2 项失败。原生退出与实际后台周期未在原生 App 验收，完整证据与冻结身份见 [验证记录](verification.md)。
