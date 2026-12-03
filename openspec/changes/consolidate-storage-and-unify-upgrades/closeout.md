# 存储升级与恢复收口

状态：第九轮存储升级、显式恢复和真实 Agent 重启续接完整通过；五份 Current、既有 Catalog 与三个工程 Change 的归档已于用户直接确认后执行，保留四个证据不足的 Proposed Scenario。2026-09-30 开始于 `74ccbf68578c8cdd9b36fd7ee0538c9eb6bc7eb7`；最终源码、产物身份和实际执行结果见 [验证记录](closeout-verification.md)。Human Definition 确认和 Accept 由 Human 独立决定，自动化证据、Current 推广和 Git commit 均不能代替它们。

## 统一问题清单

| 归组 | 现象、触发与证据 | 原因及责任边界 | 本次处理与证明 |
| --- | --- | --- | --- |
| 写入登记 | `check-storage-writers` 报 `service_bundle.rs` 指纹变化 | 已提交的配置冻结改用 `WriterLease` 与 `publish_bytes`，登记仍对应旧表达式。常规启停有 Attempt 生命周期门禁，启动测试使用独立 `test:` 身份，未证明存在生产并发缺陷 | 审查实际 owner、发布与失败语义后只更新对应登记；运行 writer 检查和既有 Service Bundle 回归 |
| 原生测试滞后 | 现有 runner/fixture 仍断言 layout 2、仅一段升级；只创建新 Agent 会话。后半段另发现 Turn 顺序、Provider load/resume 能力、历史分页及重启后模型目录准备的错误假设 | 产品已是 layout 3 / Runtime 10 / Session 17；Turn API 按 ID 返回，历史读取取决于实际协商能力并有分页边界。Agent 模型目录属于当前 App 运行期的准入前提，旧进程准备成功不能证明重启后已就绪。验收断言必须服从既有 Spec 与真实 API | 扩展既有隔离 CUA/Wry runner，证明 1→2→3、旧生产者历史回读、恢复及重复启动；首次与重启复用相同 Agent 准备逻辑，再按稳定 Turn 身份和真实历史状态验证同 Provider 绑定续聊，load 时才声称历史重放 |
| 证据与声明 | 后续实现分散在多个 active Change；来源、命令、执行结果与 Proposed 状态未统一 | 工程通过、原生执行、Agent 连续性和人工验收未独立收束 | 按来源和 Scenario 整理真实执行证据，完整合并已成立 Requirement，保留未执行与不支持边界 |
| 来源与执行凭据 | Project removal 旧来源由测试 helper 建立；Bundle Runtime 的存储测试在已有记录中缺明确执行结果 | 旧 `2d20cc088` writer 的 schema、phase 和实际可达 receipt 与 helper 一致，现有声明仅为精确旧格式识别；测试发现不等于执行 | 保留现有 fixture 并记录来源核查；本轮 Bundle/来源 24 项已执行通过，不扩大为所有历史二进制支持 |
| 恢复声明范围 | 完成态备份不依赖旧执行器的 Proposed Scenario 使用泛称 | 实际生产者和测试只属于 Core Project 恢复；Host App 准备代次回滚另有原执行器与未发生后续写入约束 | 将本次声明准确限定到 Project；不扩展 App 恢复实现 |
| 原生恢复自拒绝 | 第三轮双 Project 升级、历史回读及再次启动通过；显式恢复返回 `Project execution or removal is active` | `restore_project_storage` 先用 `begin_project_execution_stop` 写入 `stopping_projects`，随后唯一消费者 `quiesce_if_active` 把同一标记当作外部冲突。其他使用方已采用持有 fence 的停止路径，没有该重复拒绝 | 在 Host 恢复 owner 明确已持有原 stop guard，保留外部启动/移除与活跃工作拒绝；验证自身 guard 成功、并发拒绝、失败释放/重试，再执行同一原生恢复入口 |
| 恢复计划有效期 | 第五轮越过原 guard 自拒绝后，Core 拒绝 `Restore source changed after planning` | 既有 Project Stop 会结清业务并持久化命令回执，即使停止结果为空也会改变来源。当前中英文恢复警示已要求停写改变来源后重新检查并确认计划；脚本既复用了重启前计划，又漏掉这一步明确确认 | 保留生产停写及 Core 原计划校验。脚本先取得本次启动的新计划，验证停写导致的安全拒绝、原历史/备份保留，再独立确认同一备份的新计划完成恢复；不得自动重算生产计划或以重排步骤绕过拒绝 |
| 原生恢复准入时机 | 第六轮已验证第一次来源变化拒绝与新计划确认，第二次请求返回精确的 `Managed process or Agent connection work is still active; settle it before restoring data` | Host 在任何恢复写入前拒绝活跃受管进程或 Agent 连接工作。启动探测与连接是候选占用者，但日志未保留 owner 快照，具体 producer 的根本原因尚未确认；没有证据证明生产门禁错误 | 仅在验收脚本中处理此精确准入拒绝：核对完整已确认计划、当前格式、无 pending restore、历史事实与备份均未变后，有界等待并重新提交同一计划。其他错误立即失败，持续忙则保留阻塞证据；不自动换计划、不改生产门禁 |
| Agent 恢复后工具目录丢失（后续明确纳入） | 第八轮原生升级、恢复与首轮 Draft 通过；第二 Turn completed、绑定未变，但 Provider 尝试 `sdable_create_change` 时函数不可用，工具目录为空，没有第二 Draft | Host 的 history guard 同时隐藏只读目录，stdio MCP 初始化又缓存该空目录；恢复结束不改变工具名称，无法触发旧缓存刷新。新增真实 bridge/stdio 回归已先复现再通过 | 用户后续明确授权按 ACP 成熟协议修复。独立 fix `4d7619de` 分离发现与执行并删除缓存；Agent runtime 161 项、MCP 契约 12 项及第九轮真实原生续接通过，原绑定加载历史后成功创建第二 Draft。完整记录见 [MCP 恢复修复](../delegate-conversation-history-to-agents/mcp-recovery-fix.md) |

新发现先并入上述责任分组。2026-09-30 用户明确要求：本次目标以外的旁路问题只记录、不处理；随后单独授权了上表 ACP 工具发现 fix。该授权仅扩入此已确认问题，其他旁路边界保持不变。未证明的并发或外部修改问题不加运行时特判。

## 首发支持范围

本轮保持已登记的开发期来源和数字版本，不实施基线重编号、数据删除或隐式历史迁移。支持应用正常生产和明确登记的来源、正常中断、写入失败与已实现的显式恢复；未知或未来格式保留原件并报错。

| 所属对象 | 已登记来源与当前目标 | 验证方式 |
| --- | --- | --- |
| 应用集合 | 七类旧 JSON 集合 → app layout 1；Agent intents 的 raw 1 / managed 2、退役 routes 和 project-removals 按各自精确登记 | 所属 Host/Core 测试逐源校验、备份、重开和重复执行；隔离原生七源集合准备 |
| Project 布局 | split → 2 → 3；layout 1 → 2 → 3；layout 2 → 3 | 真实中间版本、逐步注册、失败原子性及集合发布恢复；代表性原生旧项目升级与二次启动 |
| Runtime | raw 8 / 明确缺失 → 9 → 10；managed 9 → 10 | 冻结旧定义及真实 Runtime9 producer fixture，校验业务 payload 和诊断字段的有限变化 |
| Authority / Session | Authority 5 → 6；Session 10、11 ledger、11 provider、14、15、16 → 17 | 两个旧执行器的十二份 SQL 产物、分支来源识别、历史事实与回执不变、目标读取和再开 |
| 项目配置 | Principles 及 Guides 的明确无版本来源，Guides 的已登记缺失来源 | 精确旧格式或精确缺失条件、归属、CAS 与正式目标格式 |
| Bundle Runtime | 已登记的 service-process、preview-tauri-process、tilt-owner 无版本来源 → 1；退役 foreground 只按退役协议识别 | 所属 Node 存储转换、备份、重复执行和拒绝测试；版本声明与实际产物分别核对 |

兼容性清单仍由真实模块声明生成，本文不建立另一份可执行支持白名单。逐源机械证据和代表性原生/真实 Agent 证据分层记录，不把每个来源都跑一次 Agent 当成新的门禁。

## 恢复与未纳入范围

- 同一有效执行器的中断通过原维护请求恢复；已提交步骤以正式版本重新读取判断，响应丢失不触发重复转换。
- 未完成请求的执行器已变化时，保留原身份、来源、备份与诊断。符合既有 `BackedUp`、唯一请求、未移动集合及来源/备份一致条件时，可由明确授权的离线操作中止原请求后重新规划；其他阶段仍需匹配的恢复环境。该边界不声明跨执行器自动退役或自动丢弃暂存。
- 已完成 Project 升级备份的显式恢复依据原计划、回执和快照内容，并验证当前目标；它不继续执行旧转换，不要求旧执行器源码与今日字节相同。恢复是明确的数据替换操作，不能由普通失败自动触发。
- App 准备代次回滚属于 Host 的另一条恢复路径：只有未发生后续业务写入且原执行器身份匹配时，才显式恢复原七来源并保持业务启动关闭；本轮不将 Project 的跨执行器恢复声明扩大到此路径。
- 保留当前准备/导入元数据与受管路径校验，保留未知 SQLite trigger 拒绝。本轮撤回此前尚未实施的自动暂存清理、宽松元数据与额外 trigger 提案，设计记录保留其未实施事实。
- 不承诺任意外部改库后的兼容或自动修复。进程中断证据不称为断电认证；签名内部更新和自动更新渠道不属于本轮手动安装构建的验收声明。

## 证据层与完成条件

1. 源码/登记：实际注册链、旧定义、来源 producer 和版本声明一致，writer、兼容性与发布归属检查通过。
2. 机械执行：所属实现测试实际执行成功，覆盖成功、失败、恢复和重复打开；单独列出 ignored，不把测试发现当通过。
3. 隔离原生：同一最终构建在随机 App identity 和临时 Project 中升级、显式恢复、业务回读及二次启动；记录来源与产物身份，不使用正式用户数据。
4. 真实 Agent：同一原生构建产生真实会话，重启后按实际协商能力检查历史状态并在同一绑定会话继续，通过独立业务读取核对结果。支持 load 时验证实际历史重放；仅支持 resume 时明确记录可继续但无可读历史，不声称 `session/load` 成功；不可用或绑定丢失仍须失败。旧 SQL fixture 没有真实 Provider binding，不能把它伪称为可续接的旧 Codex 会话；旧数据保留与当前 Provider 连续性分别证明。该区分复用 `delegate-conversation-history-to-agents` 的既有 ACP Requirement。
5. 治理：已成立行为完整推广 Current，保留未修改 Scenario，关联 coverage 和清理相应 delta；未执行、延后及人工验收保持准确状态。
6. 工程交付：审查本任务 staged diff，完成相称验证并提交清晰 commit。单独说明工程交付与 Human 决策、产品发布的边界，不由测试代签。

## 文件与执行所有权

协调主代理拥有 Spec、coverage、支持边界、统一问题清单、最终验证和提交。实现代理只修改审查后的 writer 登记；验收代理拥有现有原生 runner、隔离 fixture 及必要的内聚测试 helper。Cargo 构建串行调度并使用本任务独立 target；原生打包使用新临时 source/target，不复制或修改其他 worktree 的编译缓存。已有正式生产恢复记录复用其真实证明范围，不再次操作正式数据。
