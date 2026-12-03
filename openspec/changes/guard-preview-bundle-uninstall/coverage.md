# Scenario coverage

## 2026-10-02 方案验收计划

状态：以下为当前差量的 Scenario 验收计划（不代表全部通过）。用户反馈修订将停止并升级替换为无占用升级及按钮旁说明，并增加资源能力与 Bundle 形状分离的验收。每行保留验收设计；本次实际执行结果及缺口见下方实施映射与 [implementation-verification.md](implementation-verification.md)，不得把计划行直接当作通过结果；不虚构未来测试函数名。相邻行应复用能够证明同一事实的最小用例，不要求一行一个测试。未修改的完整 Requirement Scenario 保留为回归范围。

Spec 地址由能力、Requirement 与 Scenario 共同确定。产品施工时把实际用例接入既有 Catalog，记录发现、实际命令、执行结果和产物隔离；单元 / fixture 不能替代原生与真实 Agent 证据。当前方案修订的文档校验见 [revision-verification.md](revision-verification.md)，首版记录见 [plan-verification.md](plan-verification.md)。

### managed-component-delivery

来源：[Current](../../specs/managed-component-delivery/spec.md) 中的运行占用 Requirement 与[剩余 Spec delta](specs/managed-component-delivery/spec.md)。本节为验收设计；实际执行层级见后文。

| Requirement / Scenario | 计划验证与判定 | 所需证据层 |
| --- | --- | --- |
| Preview Bundle 由 Human 明确安装并原子发布 / 所需 Preview Bundle 尚未安装 | 从 Human / Agent 请求未安装 Preview，确认配置不可用且没有下载副作用。 | Host 契约＋真实入口 |
| Preview Bundle 由 Human 明确安装并原子发布 / Human 升级 Preview Bundle | 占用时直接调用升级被拒；用户独立完成清理后升级，核对先校验、再切版、再退役，全程无运行启停。 | 交付集成＋原生 |
| Preview Bundle 由 Human 明确安装并原子发布 / 当前版本不允许重新安装或降级 | 以相等 / 较低候选调用真实安装边界，确认拒绝且不发生下载或替换。 | Registry 邻近单元 |
| Preview Bundle 由 Human 明确安装并原子发布 / Human 卸载 Preview Bundle | 有占用时拒绝；无占用时卸载，分别注入提交前和提交后失败，核对原安装保留或未安装且待清理投影。 | 交付集成＋Settings |
| Preview Bundle 由 Human 明确安装并原子发布 / 下载的 Bundle 验证失败 | 分别提供签名、摘要、归档、协议和平台不合法的材料，确认发布前拒绝且旧安装不变。 | 交付集成 |
| Preview Bundle 由 Human 明确安装并原子发布 / Bundle 验证成功 | 暂存验证后提交；在并发读取与重启中只观察完整旧版或完整新版。 | 交付集成 |
| Bundle 版本不可用是预期配置状态 / 大版本升级后只有旧 Bundle | 本机只有旧包时请求模板，确认不可用投影和管理入口，不调用旧模板。 | Host 契约＋Settings |
| Bundle 版本不可用是预期配置状态 / 冻结版本缺失或安装恢复 | 移除匹配材料后查询、停止；恢复受支持材料后刷新，确认没有自动保存或启动。 | Host 集成＋原生 |
| Preview 可用版本由签名 Catalog 决定 / Catalog 单独提升一个 Preview | 签名 Catalog 只提升一个身份，验证候选、资格和安装目标一致，其他身份不变。 | Registry 邻近单元 |
| Preview 可用版本由签名 Catalog 决定 / Catalog 无法提供有效候选 | 失效来源、签名、协议、平台和重复候选均拒绝；核对已安装版本继续可用。 | Registry 邻近单元 |
| Preview 可用版本由签名 Catalog 决定 / Catalog 候选不高于已安装版本 | 复读候选不高于活动版本，确认拒绝且无网络下载或文件替换。 | Registry 邻近单元 |
| Preview 可用版本由签名 Catalog 决定 / 检测后 Catalog 变化 | 检测后替换 Catalog，再执行升级；确认候选变化使请求失败且不采用缓存 URL。 | 交付集成 |
| Preview 可用版本由签名 Catalog 决定 / 未检测时读取已安装版本 | 重启后保留多个材料目录，确认只按活动记录选版本，且读取不发 Catalog 请求。 | Registry 恢复集成 |
| Bundle 卸载资格由 Host 运行占用投影 / 使用中的 Preview 禁用所有卸载入口 | 复用占用测试覆盖准备至未确认清理，菜单、详情、确认框均投影禁止卸载，无关包可用。 | Host 契约＋Settings |
| Bundle 卸载资格由 Host 运行占用投影 / 停止完成后释放占用 | 最后一个 owner 确认释放后刷新占用；仅历史 Capture / 配置存在时卸载恢复可用。 | Host 集成＋Settings |
| Bundle 卸载资格由 Host 运行占用投影 / 项目资源和失败恢复保留所需版本 | 复用项目、启动测试、Tilt 记录组合；重启后保持整组占用，清理完成后才释放。 | Host 恢复集成 |
| Bundle 卸载资格由 Host 运行占用投影 / 旧页面请求和并发启动不能绕过保护 | 并发启动与锁内卸载回查，发送旧页面请求；确认有占用不删除任何有效材料。 | 并发集成＋Settings |
| 升级仅在目标 Bundle 无占用时执行 / 使用中的 Preview 禁用所有升级入口 | 复用完整运行 / 测试占用组合，检查列表、详情与确认入口禁用且邻近原因可直接阅读；无关 Bundle 可升级，Host 不调用 stop。 | Host 契约＋Settings |
| 升级仅在目标 Bundle 无占用时执行 / 停止完成后恢复升级资格 | 先点击停止并保留一个未结 owner，按钮保持禁用；最后确认后刷新可用但不自动升级，历史引用不阻塞。 | Host 集成＋Settings |
| 升级仅在目标 Bundle 无占用时执行 / 占用未知时禁用升级 | 使占用读取失败，确认按钮禁用及附近诊断；恢复读取仍有占用则不放行，确认空闲才恢复。 | Host 错误契约＋Settings |
| 升级仅在目标 Bundle 无占用时执行 / 旧页面升级请求和候选变化 | 页面可升级后分别建立新占用、保留使用锁或更换候选；直接请求均拒绝，安装及运行不变，页面更新原因。 | 交付并发集成＋Settings |
| 升级仅在目标 Bundle 无占用时执行 / 升级与新启动并发 | 控制启动和升级获取既有使用锁的先后，核对先启动则升级拒绝、先升级则新启动无资源产生，清理独立可执行。 | 交付并发集成 |
| 升级仅在目标 Bundle 无占用时执行 / 未打开 Project 保留升级占用 | 从登记的未打开 Project 读取相关资源并禁止升级；无关离线项目不阻塞，相关读取失败保持拒绝。 | Host 恢复集成 |
| Preview 安装只有一个活动版本且退役可恢复 / 发布前失败或取消 | 在无占用升级的下载、验证和提交前分别失败 / 取消，核对旧活动安装不变，仅本次暂存被清理且无运行启停。 | 交付故障集成 |
| Preview 安装只有一个活动版本且退役可恢复 / 活动版本提交前中断 | 材料准备后、引用提交前中断 Host，恢复旧版；随后产生占用再显式重试，确认重新检查并拒绝。 | 交付重启集成 |
| Preview 安装只有一个活动版本且退役可恢复 / 活动版本提交结果未知 | 让原子提交响应丢失，分别读取已提交 / 未提交 / 记录不可读情形，确认不猜版本。 | 存储故障＋交付集成 |
| Preview 安装只有一个活动版本且退役可恢复 / 新版生效后旧材料回收失败 | 提交新版后注入退役失败并重启；使用新版建立新运行后重试退役，确认旧材料不可选且新运行不受影响。 | 交付故障集成＋Settings |
| Preview 安装只有一个活动版本且退役可恢复 / 升级完成但响应丢失 | 成功后丢弃响应，再次提交同一操作，确认没有重复安装或运行启停。 | 交付重试集成 |
| Preview 安装只有一个活动版本且退役可恢复 / 已有多版本安装进入单版本模型 | 用精确登记的真实来源转换多版本记录；有占用拒绝升级，用户清理后切版并退役，历史身份保持。 | 存储逐段单元＋原生 |

用户确认卸载原则后追加的验收：

| Requirement / Scenario | 计划验证与判定 | 所需证据层 |
| --- | --- | --- |
| Preview 安装只有一个活动版本且退役可恢复 / 卸载活动身份提交前失败 | 在活动身份提交前失败，核对旧记录、完整材料不变；不确定提交回读真实记录。 | Registry 邻近故障单元 |
| Preview 安装只有一个活动版本且退役可恢复 / 卸载提交后材料清理失败 | 部分删除或完成记录写入失败后仍未安装，保留准确错误、待清理和 UI 重试入口。 | Registry 故障契约＋Settings |
| Preview 安装只有一个活动版本且退役可恢复 / 卸载清理中断或响应丢失 | 重开 Registry 后继续原操作；已删除视为完成，重复重试不触及后来安装的版本或其他材料。 | Registry 恢复集成＋Settings |

### workspace-runtime

来源：[Spec delta](specs/workspace-runtime/spec.md)。本节为验收设计；实际执行层级见后文。

| Requirement / Scenario | 计划验证与判定 | 所需证据层 |
| --- | --- | --- |
| Bundle 持有连续执行上下文 / 本机 Setup 状态传入 Start | 运行含变量导出、工具选择和 cd 的 Setup / Start，观察同一 Shell 状态且用户 PATH 不被覆盖。 | 本机执行集成 |
| Bundle 持有连续执行上下文 / Setup 或环境初始化失败 | 分别触发初始化超时、失败及 Setup 非零；Start 未执行，资源回收与原阶段错误均可观察。 | 执行故障集成 |
| Bundle 持有连续执行上下文 / 容器和本机共用执行合约 | 经同一配置分别运行 Web / backend / Tauri 的资格测试及 Attempt，核对 Host 直接进程登记及运行器正常级联关闭。 | 本机 / 容器集成 |
| Bundle 持有连续执行上下文 / Tauri Provider 经 Service 入口导入 | 从不同入口目录导入 Tauri Provider，经 Host 资源边界启动；失败重试保持同一归属。 | Provider 集成 |
| Bundle 运行可对账并保护资源 / Host 或 Bundle 重启 | 在执行结果未知时重启 Host 或 Provider，核对资源后返回真实状态，不重放启动命令。 | Host 重启集成 |
| Bundle 运行可对账并保护资源 / 清理失败或版本仍被引用 | 清理失败后尝试升级与卸载均拒绝；缺包仍可重试回收，完成后历史引用不长期锁住材料。 | Host 故障集成 |
| 启动项以整体执行验证 / 多节点整体启动与失败清理 | 多节点含共享依赖，观察顺序与单次启动；失败及分配前校验失败均结算，未清理前不创建新轮。 | 启动测试集成 |
| 启动项以整体执行验证 / 更新配置后保留上次结果但资格失效 | 修改有效配置 / 依赖 / Node 等输入，保留旧结果但失去资格，只有主动测试产生新记录。 | Core 单元＋Host 集成 |
| 启动项以整体执行验证 / 仅升级 Preview 后保留资格并提示 | 只升级 Bundle 时保留原测试资格并提示版本；主动重测失败或不兼容时取代旧通过 / 阻止执行。 | Core 单元＋UI |
| 启动项以整体执行验证 / 启动项图呈现整体测试 | 复用现有整体测试 UI 用例核对节点、状态、按钮、1.2 秒展示延迟、关窗重开与持久读取。 | UI 回归＋Host 契约 |
| 启动项以整体执行验证 / 用户取消正在执行的测试 | 按测试身份取消当前轮，等待已发操作收束并逆序清理；过期取消不影响新轮。 | 启动测试取消集成 |
| Preview 启动与清理遵循同一进程归属 / 冷启动使用完整预算 | 用受控时间的真实执行边界验证超过 90 秒但仍在配置预算的启动，不被旧短超时截断。 | Provider 预算契约 |
| Preview 启动与清理遵循同一进程归属 / 停止包含忽略 TERM 的子进程 | 生成忽略 TERM 的子进程，分别验证允许强制终止与正常应用退出待关闭；核对组成员实际退出。 | 本机进程集成 |
| Preview 启动与清理遵循同一进程归属 / Provider 在启动后被中断 | 在登记后、Ready 前中断 Provider，移除测试 Bundle，再经统一清理入口确认进程与工作区结果。 | Provider 故障集成 |
| Preview 启动与清理遵循同一进程归属 / 已记录的 PID 身份不符 | 制造记录与实际进程启动身份不一致，确认拒绝信号、保留诊断，旁边真实进程仍存活。 | 本机身份集成 |
| Preview 资源由 Host 登记并独立回收 / Bundle 缺失且 Host 已重启 | 隔离安装中启动两组 Preview，移除一组 Bundle 并重启 Host，经停止 / 删除入口回收且另一组不变。 | 原生＋真实 Agent |
| Preview 资源由 Host 登记并独立回收 / 资源登记失败 | 在准备和实际身份持久登记点注入失败，用副作用哨兵证明业务命令未放行，核对已持有资源回收。 | Host 登记故障集成 |
| Preview 资源由 Host 登记并独立回收 / 登记与运行结果之间中断 | 在准备、登记、放行和 readiness 各边界中断；放行前通道断开无孤儿，重启核验资源及执行次数，不重放。 | Host 重启集成 |
| Preview 资源由 Host 登记并独立回收 / 清理回执已写而运行投影未结算 | 写入同代有效 Service 回执后中断投影，留下 Tilt / worker；重试只在所有 owner 完成后结算整组。 | Host 恢复集成 |
| Preview 资源由 Host 登记并独立回收 / 旧清理结果晚于新运行返回 | 延迟旧回收结果至新代次启动后返回，确认新运行和新代次占用未被修改。 | 代次并发集成 |
| Preview 资源由 Host 登记并独立回收 / 容器或辅助资源尚未释放 | 保留一个未退出的已登记进程组或辅助 worker，确认继续通知、等待及重试；内部容器/浏览器正常级联，异常逃逸后代不扩张为成功条件。 | 容器 / 原生集成 |
| Preview 资源由 Host 登记并独立回收 / 缺包同时缺少可靠资源归属 | 缺包配合未知 / 缺损记录、身份不符或另一 Host lease，确认不发猜测信号、保留原件且不写 settled。 | Host 拒绝契约＋本机 |
| Preview 资源由 Host 登记并独立回收 / 接入明确支持的旧资源记录 | 逐段使用真实历史格式验证 payload、原子失败与重试；监测信号及 Provider 调用均为零，未知来源拒绝。 | 存储逐段单元＋业务回读 |
| Preview 资源由 Host 登记并独立回收 / 不同 Bundle 共用资源能力 | Web 与 Tauri 经同一通用进程入口登记和关闭；变更 / 移除材料后核验已登记进程；确认 Host 不解释容器身份或 Bundle 配置。 | 本机 / 容器集成＋边界审查 |
| Preview 资源由 Host 登记并独立回收 / 资源形态超出 Host 合约 | 拒绝资源执行协议 v1 及 container 旧字段，确认执行前失败；v2 普通进程中的运行器仍可通过库持有并正常清理内部资源。 | 资源准入契约 |

### preview-runtime

来源：[Spec delta](specs/preview-runtime/spec.md)。本节为验收设计；实际执行层级见后文。

| Requirement / Scenario | 计划验证与判定 | 所需证据层 |
| --- | --- | --- |
| Bundle 缺失不剥夺 Preview 资源管理 / 缺包时查询和停止仍可用 | 移除测试 Bundle，经 Human 与绑定 Agent 查询，核对资源、材料、操作投影及历史读取，无副作用。 | Host 契约＋真实 Agent |
| Bundle 缺失不剥夺 Preview 资源管理 / 缺包时请求新启动或专属操作 | 缺包时调用新启动及依赖 Bundle 的交互，确认拒绝且未加载其他版本，停止入口仍可用。 | 入口契约＋原生 |
| Bundle 缺失不剥夺 Preview 资源管理 / Human 与 Agent 共用缺包回收 | 从 Human、Agent、项目、退出及已授权删除入口执行同一故障用例，核对原租约 / 关闭策略和状态。 | 入口集成＋原生 / Agent |
| Bundle 缺失不剥夺 Preview 资源管理 / 回收失败保留诊断与重试 | 在身份、释放和结果持久化边界注入失败，检查 producer → Host 投影 → 实际消费者保留同一结构化错误。 | 错误契约＋UI / Agent |
| Bundle 缺失不剥夺 Preview 资源管理 / 缺少可选执行工具仍可回收 | 隔离测试中移除 Bundle/Node 入口或可选驱动，仍可通知已登记存活进程；通用身份核验或停止失败如实返回，不需要 Host 专用适配器。 | 原生 / 容器集成 |

### service-configuration

来源：[Spec delta](../clarify-preview-runtime-configuration/specs/service-configuration/spec.md)。本节为验收设计；实际执行层级见后文。

| Requirement / Scenario | 计划验证与判定 | 所需证据层 |
| --- | --- | --- |
| Bundle 配置按修订冻结 / 修改配置不改变正在执行的运行 | 编辑运行中的 Service，旧 Basis 保持且升级被占用拒绝；用户独立清理后才允许升级和显式重启。 | Core 单元＋Host 集成 |
| Bundle 配置按修订冻结 / 旧配置明确失效 | 将旧技术字段及不支持格式送入真实配置边界，确认要求重建且不进入旧执行协议。 | 配置契约 |
| Bundle 配置按修订冻结 / 运行期间配置差异仅提示 | 更改配置、依赖或活动 Bundle，验证差异提示可聚焦且不阻塞停止 / 删除 / 状态，停止后消失。 | Host 契约＋UI |
| Bundle 配置按修订冻结 / 确认停止后使用当前服务配置 | 整组清理后同一 Attempt 显式重启，核对当前活动包、新 Basis 修订及保留的目标选择 / 空 Basis。 | Core / Host 集成＋原生 |
| Bundle 配置按修订冻结 / 合法 JSON 重排不改变配置身份 | 对受支持 service.json 仅重排键和缩进，验证结构身份不变；真实差异未确认停止前不能覆盖。 | 配置恢复集成 |
| Bundle 配置按修订冻结 / 清理失败保留重试材料 | 清理失败时修改配置并移除 Bundle，重试可执行但未确认前禁止新 Basis 与成功回执。 | Host 故障集成 |
| Bundle 配置按修订冻结 / 停止观察与监督清理分离 | Service stopped 而监督未释放，确认重冻先完成原停止，监督失败时旧 Basis 仍可重试。 | 监督集成 |
| Bundle 配置按修订冻结 / 配置变化保留历史截图 | 新配置移除依赖或展示能力，确认旧 Capture 可读且无旧 endpoint / 控制；历史绑定不阻塞清理。 | Core / Host 集成＋UI |
| Bundle 配置按修订冻结 / Bundle 操作结束释放使用锁 | 复制操作描述符后离开作用域，核对使用锁释放；另一活动共享使用者仍能阻止破坏性操作。 | 锁邻近单元＋并发集成 |
| Bundle 配置按修订冻结 / 新版拒绝现有服务配置 | 升级后由 Human / Agent 显式启动不兼容配置，确认创建资源前拒绝，历史身份和配置保持且无回退。 | 配置契约＋真实 Agent |

## 2026-09-30 历史卸载保护映射

以下是原范围的测试映射，实际历史结果仍见 [verification.md](verification.md)。它不证明新增的 Host 独立回收、单版本切换、提交恢复或数据转换，也不覆盖本次修改后的全部语义。

| Scenario | 验证 |
| --- | --- |
| 使用中的 Preview 禁用所有卸载入口 | bundle_usage::tests::runtime_states_use_frozen_bundle_and_release_only_after_stop；settings-closeout：occupied Bundle actions follow Host invalidation |
| 停止完成后释放占用 | bundle_usage::tests::runtime_states_use_frozen_bundle_and_release_only_after_stop；settings-closeout：occupied Bundle actions follow Host invalidation |
| 项目资源和失败恢复保留所需版本 | bundle_usage::tests::project_receipts_protect_bundle_after_restart；bundle_usage::tests::startup_test_retains_bundle_until_cleanup；workspace_tilt::ownership::tests::current_tilt_owner_retains_entire_run_after_service_settles；preview_bundle::delivery::tests::uninstall_rechecks_usage_under_exclusive_guard |
| 旧页面请求和并发启动不能绕过保护 | preview_bundle::delivery::tests::uninstall_rechecks_usage_under_exclusive_guard；service_bundle::tests::exact_bundle_and_cross_process_uninstall_guard_fail_closed；settings-closeout：occupied Bundle actions follow Host invalidation |


原命令投影序列化契约由 commands::preview_runtime::bundle_usage_response_tests::status_serializes_required_in_use_field 覆盖；2026-10-02 本轮已在 bundle_usage 定向批次实际重跑并通过。

## 2026-10-02 实施证据映射（部分）

本节列的是已执行的最小证据与其上限；没有列出的计划行继续待验收。Rust 模块过滤、具体命令、完整 Catalog 失败与环境限制统一见 [implementation-verification.md](implementation-verification.md)。Current coverage 仍由既有 Catalog 验证，本表不将 Proposed Scenario 推广为 Current。

| Scenario / 关联边界 | 本次实际证据 | 状态与限制 |
| --- | --- | --- |
| 资源登记失败；登记与运行结果之间中断 | resource_owner::process 的 failed_registration_reaps_gate_without_starting_command；protocol_gate_preserves_stdin_after_durable_registration | Host 实际进程与持久门闩通过；全部中断点和原生重启链尚未穷尽 |
| 旧清理结果晚于新运行返回 | same_generation_is_recovered_and_stale_ticket_cannot_stop_it；old_ticket_cannot_observe_or_stop_new_generation | ticket / owner 代次拒绝通过；完整 UI 迟到事件回写链仍待端到端验收 |
| 正常退出和强制停止保持原关闭策略 | normal_stop_keeps_owner_pending_until_process_is_gone；registered_process_is_observed_and_stopped_by_persistent_identity | 本机 owner 正常 / 显式关闭通过；安装 App 退出策略未实测 |
| 缺包同时缺少可靠资源归属 | service_bundle::recovery_tests::unknown_legacy_owner_is_not_forged_stopped_from_a_receipt；writer_lease_excludes_another_host_process | 不用历史 settled 猜停止、另一 owner 排他通过；未知来源保留原件 |
| 容器或辅助资源尚未释放 | one_helper_identity_failure_does_not_skip_independent_cleanup；helper_recovers_after_volatile_activity_is_lost；5 项实际 macOS 适配器文件系统验收 | helper 独立清理及整组未结通过；没有启动容器 VM |
| 接入明确支持的旧资源记录 | resource_import 3 项、resource_owner legacy / import 测试、storage-maintenance 定向测试 | 精确生产者格式、重复导入和拒绝未知通过；没有真实用户生产数据样本 |
| 停止完成后释放占用；项目资源和失败恢复保留所需版本 | bundle_usage 5 项；workspace_tilt ownership 9 项复验 | 同代 owner 及整个运行结算后释放；使用真实 prepare / stop fixture，历史回执不能绕过 owner |
| 使用中的 Preview 禁用所有升级入口；占用未知时禁用升级；停止完成后恢复升级资格 | Settings 中英文 occupied Bundle actions / failed occupancy refresh | 4 项定向通过，完整 browser run 中再次通过；为浏览器 fixture |
| 旧页面升级请求和候选变化 | Settings 中英文 rejected upgrade rereads Host occupancy；upgrade_checks_usage_before_and_inside_the_existing_material_lock | 2 项 UI 与锁内双重检查通过；完整候选变更 / 并发次序矩阵仍待验收 |
| 未检测时读取已安装版本 | old_directories_require_explicit_import_and_newer_stray_dir_never_selects_itself；damaged_installation_record_does_not_fall_back_to_directory_selection | 唯一活动记录及拒绝目录回退通过 |
| 活动版本提交前中断 | precommit_recovery_keeps_old_activity_and_cleans_only_its_candidate | Registry 恢复单元通过；原生进程中断尚未实测 |
| 新版生效后旧材料回收失败 | committed_new_material_remains_active_while_old_retirement_is_retryable | 保留新版、退役诊断及重试通过；真实下载 / 宕机全链尚未实测 |
| 已有多版本安装进入单版本模型 | former_publisher_manifest_fixtures_import_as_v1_installations；旧目录明确导入用例 | producer-shaped fixture 和二次打开通过；不等于真实生产升级验收 |
| Bundle 操作结束释放使用锁 | operation_guard_releases_its_lock_even_with_duplicated_descriptor；exact_bundle_and_cross_process_uninstall_guard_fail_closed | 操作 scope 退出及共享使用者保护通过 |
| 回收失败保留诊断与重试 | 错误边界 22 项；native / environment / provider 错误定向测试 | producer 与客户端的稳定错误及次生错误保留通过；真实 Agent 消费未执行 |
| Human 卸载 Preview Bundle | signed_catalog_controls_candidate_refresh_upgrade_and_uninstall | 首次批次失败保留历史；原则确认后原断言复验通过，Registry 共 35 通过、1 项签名发布 live 未执行 |
| 卸载活动身份提交前失败 | uninstall_commit_failure_preserves_complete_old_material；uninstall_rechecks_usage_under_exclusive_guard；uninstall_rejects_a_shared_bundle_use_without_detaching_material | 实际目录写入权限失败、占用和使用锁拒绝时保留活动记录与材料，通过 |
| 卸载提交后材料清理失败 | partial_uninstall_cleanup_remains_detached_and_retries_after_reopen；Settings 中英文 uninstall cleanup failure retries and restores installation entry | 实际 remove_dir_all 权限失败留下本操作 retired 目录；未安装、待清理、持久错误身份及显式重试通过 |
| 卸载清理中断或响应丢失 | settlement_write_failure_keeps_detached_operation_and_primary_error；同上重开/幂等测试；Settings 中英文 stale cleanup retry preserves a later installation | 完成记录写入失败保留操作和主/次错误；恢复、重复及旧页面重试保留后来安装的版本，通过；实际杀进程时序未另行实测 |
| Bundle 缺失且 Host 已重启；Human 与 Agent 共用缺包回收；缺少可选执行工具仍可回收 | 已接入统一 Host owner，定向 service_bundle / preview_provider 通过 | 原生 App、VM、真实绑定 Agent 端到端证据未完成，不标 Scenario 成立 |
| 确认停止后使用当前服务配置；新版拒绝现有服务配置 | 保留协调的 configuration delta 与既有准入边界 | 完整配置重冻与升级后 Agent 首次启动待验收 |

完整浏览器 Catalog 首次批次未通过。原则确认后，完整 Settings 文件为 20 通过、4 失败；这四项在实施前生产源码（Git `fe4de760`，该提交只增加原则文档）的隔离快照中均复现，断言与实际值一致。未修改或跳过它们，也不将整份文件声明为通过；其余 browser 失败没有基线结论。详见实施记录。


## 2026-10-03 简化边界追加映射

本轮以修订后的 delta 为准，旧平台清理器与异常后代零残留假设已移除。下表是计划与实现位置映射，实际结果见 [简化边界实施记录](simplified-boundary-verification.md)；不把 fixture 或源码检查写成原生/Agent 通过。

| Requirement / Scenario | 验证设计 | 所需证据层 |
| --- | --- | --- |
| Preview 专属运行能力随 Bundle 交付 / 未安装 Web Preview 不承担其运行器 | App 构建不调用 Web Swift stager，Tauri resources 不含该可执行文件；完整 Web/Tauri tar 内容分别核对。 | 打包执行＋产物检查 |
| Preview 专属运行能力随 Bundle 交付 / Web Bundle 提供完整专属运行材料 | Web tar 含 preview-host/sdable-preview-host 与来源说明；Host probe 从已验证 Bundle 定位并传入 runtimeRoot，缺材料无旧 adapter 回退。 | 打包＋Host probe 契约＋原生 |
| Preview 资源由 Host 登记并独立回收 / 正常关闭沿运行器级联 | Host CLI 通过 SIGTERM 通知 fixture parent，parent 关闭独立进程组 child 并等待；浏览器 worker 通过 EOF 完成 finally；另验真实浏览器与容器。 | 受控进程集成＋原生 |
| Preview 资源由 Host 登记并独立回收 / 异常终止不扩大回收范围 | 旧 v1 容器 fact 可读，Host stop 只操作测试自身受控进程；旧 cleanup/adapter/协议入口不存在；不测试或宣称任意后代零残留。 | Host 邻近单元＋入口审查 |
| Preview 资源由 Host 登记并独立回收 / 私有文件限定本次运行目录 | Swift per-run store 与共享 ImageStore/Kernel 分离；同目录新代次重建私有实例空间且可再次启动；浏览器实际消费 run 内 TMPDIR；不触及其他运行或共享缓存。 | Host/运行器契约＋原生文件观察 |

执行定位：Host resource_owner / resource_import / preview_browser / preview_runtime 邻近测试；release-packaging 集成；独立进程组的级联退出集成；既有 preview-startup 与 service-runtime Catalog。另已执行真实容器的正常关闭、同目录新代次、移除测试 Bundle 后关闭及另一运行隔离，真实 Playwright 和 Codex ACP 同 Page 场景亦通过；具体结果见实施记录。Current 不推广，原生 App/Host 重启及缺包 Agent 操作等剩余证据不因这些结果自动补齐。


## 2026-10-06 Project 占用扫描边界

本节只覆盖本轮扫描范围修订，不改变以上历史执行结果；Current 未推广。

| Requirement / Scenario | 实现与验证位置 | 证据范围 |
| --- | --- | --- |
| Bundle 卸载资格由 Host 运行占用投影 / 旧全局运行目录不参与 Bundle 占用 | `control_plane::preview::bundle_usage::tests::project_receipts_protect_bundle_after_restart`：共享根旧回执与独立项目资源并存，只有项目根参与占用，旧记录保留。 | Host 邻近单元；通过 |
| Bundle 卸载资格由 Host 运行占用投影 / 项目资源和失败恢复保留所需版本 | 同一用例保留未打开 Project、已激活未准入 Project 的占用；`invalid_settlement_never_proves_cleanup` 保留项目记录损坏时的错误。 | Host 邻近单元；通过 |
| Bundle 卸载资格由 Host 运行占用投影 / 停止完成后释放占用；升级仅在目标 Bundle 无占用时执行 / 停止完成后恢复升级资格 | 同一用例确认项目 owner 停止后释放占用；`runtime_states_use_frozen_bundle_and_release_only_after_stop`、`startup_test_retains_bundle_until_cleanup` 保留整组运行和启动测试语义。 | Host 邻近单元；通过 |

复用 Catalog `core` 的 Host `cargo test --manifest-path src-tauri/Cargo.toml --no-default-features` 发现与执行入口；本轮使用 `bundle_usage` 模块过滤进行相称验证。实际命令、修复前失败、修复后结果和原生 / Agent 限制见 [本轮验证记录](project-scoped-usage-verification.md)。


## 2026-10-15 配置页只读占用修订

本节仅覆盖本次新增的两条 Scenario；已有计划与历史证据不替代本次执行。

| Requirement / Scenario | 生产路径与邻近契约测试 | 本次执行状态与证据层 |
| --- | --- | --- |
| Bundle 卸载资格由 Host 运行占用投影 / 并行占用查询不争用资源写租约 | `resource_owner::process::settlement::tests::parallel_queries_read_committed_state_while_resource_writer_is_held`；`service_bundle::recovery_tests::concurrent_bundle_occupancy_queries_do_not_acquire_resource_writer` | 用例旨在通过真实资源 WriterLease、Barrier 和公开占用函数断言并行读取已提交状态且不改资源字节，同时断言第二 writer 拒绝。Host 测试编译被既有 fixture 阻塞，尚未执行，不声明 red/green。 |
| Bundle 卸载资格由 Host 运行占用投影 / 跨记录观察变化和真实读取失败 | `settlement::tests::main_and_helpers_retain_occupancy_until_all_are_stopped`、`committed_revision_generation_and_helper_set_changes_cannot_release_occupancy`、`corrupt_missing_and_foreign_scope_records_remain_structured_failures` | 用例旨在通过真实 managed publication 生成 revision、代次和 helper 集合变更，再调用两次生产 `read_run` 和比较函数，断言变化保留占用；尚未在 `observe_run_settled` 内做确定性交错。其他断言针对损坏、缺失、作用域拒绝及既有结构化错误。Host 测试尚未执行。 |

这些邻近测试由既有 Catalog `core` 的 Host `cargo test --manifest-path apps/desktop/host/Cargo.toml --no-default-features` 原生发现，不新增测试调度器或源码断言。升级/卸载仍复用公开占用查询和 `service_guard(true)` 内重查；既有交付并发用例因同一 Host fixture 编译阻塞尚未重跑。生产编译、OpenSpec strict、coverage 与规模检查的实际命令和限制见 query-lock-verification.md（内部记录未随公开源码发布）。原生 App、真实 Agent 和 Human Accept 本次均未执行。


## 2026-10-15 有界推广与工程收束授权

用户在已披露 Host 测试编译的三组29条基线诊断、既有 source-size 失败及未执行范围之后，明确要求“合并init并推广current”。本轮据此将完整“Bundle 卸载资格由 Host 运行占用投影”Requirement（7条 Scenario，含本次2条）移至 Current；其余 Change 继续 active。此前“未推广 / 等待验证通过后提交”的记录保留为当时状态，最新范围和工程收束依据见 [promotion.md](promotion.md)。这项授权不将测试失败改为通过，也不补足原生、真实 Agent 或 Human Accept 证据。
