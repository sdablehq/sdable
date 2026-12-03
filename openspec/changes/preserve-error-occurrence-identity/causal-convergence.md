# 统一原因链与语义验证收敛

本次修改属于既有 active Change，Current 不推广。代码、工程检查与覆盖共同消费 Spec，不建立新的行为权威。此前退出工作保留在同一隔离 checkout；本次不操作安装 App、原始 Project 数据或其他 checkout。

## 有边界的问题归集

| 问题组 | 触发、证据与最早错误边界 | 统一处理 |
| --- | --- | --- |
| 诊断叶节点丢失 | ErrorInput 同时包含文本与包装；diagnostic_source 按整个类型跳过，Message 的 source 为 None，最终原因丢失。Host transport 也依赖枚举分支。 | 输入改为拥有原生错误的统一句柄；构造入口处理适配，所有原因通过标准 Error 接口连接。句柄不作为因果节点；删除类型过滤器与旧枚举分支。 |
| IPC 验证误判 | nativeErrorsNormalized 绑定旧源码表达式；参数比较把 Option<T> 视为必填，前端只解析直接对象字面量。 | Rust AST 读取声明与注册，TypeScript 编译器读取真实调用和参数类型；比较必填、可选、未知参数。错误转换改为执行生产适配器。 |
| 更新诊断用例失配 | 本地原因已在主错误 causes，轮询原因在 additionalDiagnostics；旧断言要求两者均在附加字段。 | 验证同一错误只呈现一份且完整复制保留两份证据，不要求主证据重复进入附加字段。 |
| 写入登记遗漏 | 已停止 Service 的配置发布允许 Replace，登记仍保留 CreateNew 摘要和无条件 no-clobber 说明。 | 核对实际锁、停止条件与原子发布后同步登记；保留写入点变更审计，不把摘要相等当行为正确的证明。 |

语义检查还发现退出命令改名后，错误 Catalog 仍登记旧 `force_quit_after_failed_exit`，实际拒绝路径查找 `force_quit_app` 会 panic。这属于此前退出改动遗漏的同一契约适配：保留数值分类 90113，更新已有 Catalog 键及场景名，并用实际 ExitCoordinator 拒绝 → Host transport 证明不再 panic、拒绝不改变状态。AST 登记检查覆盖生产声明；不新增另一份命令白名单。

合并错误构造器首轮重构还遗漏了已有 `Display` 包含主错误摘要的行为，导致两项原 ACP 测试失败。统一节点在聚合构造时保留该摘要，原因和处理失败仍分别连接；保持原测试断言复验。

MCP 执行覆盖发现同一类身份断言失配：用例先后调用原生错误生产者两次，再对含 `errorId` 的两次独立失败做完整相等比较。修复测试输入关系，让一个真实生产者错误的克隆进入 Host/MCP，并继续完整比较 envelope；另验证独立生产的新失败拥有不同 ID。该修复对应既有 `One source failure reaches multiple consumers` 和 `A new attempt fails with identical text`，不改变产品身份规则。

相同根因的调用方一起适配。没有证据表明与本轮规则有关的其他 CSS、业务流程和检查不纳入重写。扫描清单只用于本次影响分析，不成为新的全局文件白名单。

## Spec 到责任模块及执行覆盖

| Scenario / 工程策略 | 身份、规则的所有者 | 发散路径与实际消费者 | 执行证明 |
| --- | --- | --- | --- |
| Text leaves and native causes survive shared projection | Core ErrorScope / ScopedError；ErrorInput 只拥有原生输入 | 构造、context、combined、领域错误的 source、Host AppResponse、rehydration、前端递归投影、MCP result | Core 邻近原因链测试；Host response 契约；实际前端 invoke 与 MCP 消费测试 |
| One source failure reaches multiple consumers | 最早分类的 Core / Host owner | scope 透传、克隆、事件／response、历史诊断恢复 | 既有 occurrence、transport、Host producer 测试及新文本叶节点断言 |
| Optional diagnostic metadata is absent | 所属错误 envelope 合约 | 缺省 errorId 的历史数据、AppResponse 检测、前端复制 | 缺省、显式提供及无效必填字段分别验证，不用可选字段作为对象身份 |
| The same occurrence arrives through response and event | 最终报告集合 | 更新操作错误与轮询快照、ErrorProjectionList、ErrorCopyButton | 实际浏览器操作验证主错误与其他观察完整复制 |
| native-api-parity | Rust command 声明／Tauri 注册与 TypeScript 调用类型 | 所有调用点；别名、变量、展开、可选属性；真实 invoke 错误适配 | AST 与类型检查正反例；生产适配器成功、失败、未知异常及可选参数测试 |
| Service 写入登记 | Service run owner | 已停止后的重新开始、writer lease、publish_bytes、恢复路径 | 既有 Service recovery 测试、writer inventory 检查 |

这里是手工建立的责任与影响映射，尚非 SDable 自动 DDD 依赖扫描。Spec 定义不变量；实体／领域服务映射用于找到生产者、调用方及消费者，不能只靠文件名或测试数量推断覆盖。

## 实现边界与成熟方案

复用 Rust 标准 Error::source 的统一因果接口；原生类型保留，所属模块仅分类一次。ErrorInput 从三变体枚举改为透明所有权句柄，不实现第二套错误身份。文本、上下文及多失败汇总使用同一带可选 cause 的本地节点；既有 ScopedError 仍拥有业务 code、errorId、context 与 handlingErrors。诊断遍历无需根据输入类型删除节点。

复用 TypeScript 7.0.2 编译器 API 提取调用、对象属性及可选性；用成熟 syn AST 解析 Rust 函数、属性与注册宏。两者均为工程工具，不进入产品运行时。编译器提供语义信息时不得退回精确源码样式；不能证明的输入明确报告。

标准原因链在线性来源列表中的既有传输格式保持，前端递归树及 handlingErrors 保持；不新增持久化 Schema 或重编号。迁移调用方只改错误适配，冻结格式快照和历史 receipt 不改。受触及的现行执行器摘要按实际代码变化，完成态历史仍按原事实保留，pending executor 匹配不放宽。

## 批次、所有权与验收

1. Core 统一输入／原因接口，适配领域与 Host 调用方，删除旧枚举和过滤路径；邻近测试覆盖文本、原生、已有身份、处理失败和恢复。
2. IPC 检查替换为 AST／类型语义；生产 invoke 测试验证成功返回、结构化失败、原生 rejection 与未知失败，参数测试验证必填与可选契约。
3. 更新浏览器断言、writer 登记、Catalog 与覆盖证据；执行 OpenSpec、Scenario coverage、相称 Rust／Node／浏览器测试、工程门禁，审查 staged diff 后按本任务边界提交。

历史失败结果保留。编译发现、实际执行、原生 App、真实 Agent 与 Human Accept 分别记录；无法执行的路径明确保留为限制。


## 当前收口状态

错误接口与 IPC 语义验证已实现，完整结果见 [verification.md](verification.md)。通过 owner 依赖发散还发现 Session 迁移摘要直接覆盖若干现行领域文件，造成“通用错误接口调整 → 历史执行器身份变化”的真实耦合。仅调用关系不足以表达这种影响；本次手工映射将发布身份依赖也记录为待决定边界。

已发布步骤不可变门禁目前失败，用户尚未决定是否将该存储边界纳入修复。保留工作区、历史摘要和失败证据；不提交、不推广 Current，也不宣称实现已完成验收。
