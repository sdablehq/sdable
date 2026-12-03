# 设计：分层配置与类型化注入

## 目标与权威归属

配置是部署者提供给应用的输入。稳定契约应保证来源与消费者解耦、同一输入得到同一有效配置、必需字段在消费者启用前校验，以及配置的作用域和生效周期可知。具体下载事件只用于验证这些契约是否落地，不决定配置体系的结构。

最小责任模块是已有构建工具中的配置解析与装配边界。它生产有效配置，Host 初始化负责分组注入；下载、更新和连接模块继续拥有各自操作、失败与恢复。没有证据需要新增跨模块业务状态机。行为权威为本 Change 的 [配置 delta](specs/application-configuration/spec.md) 及关联领域 delta；本设计只解释实现方式。

| 输入或事实 | 权威与作用域 | 配置层的边界 |
| --- | --- | --- |
| 来源、公开验签材料、可调整时限、更新开关 | 发布者提供；按领域声明配置契约 | 解析、校验并在选定生命周期内注入 |
| 用户偏好、Node、Agent、项目及 Service 设置 | 既有 ConfigurationStore 与所属领域 owner | 保持可变设置的保存、生效与恢复路径 |
| 协议版本、错误身份、验签和合法状态等不变量 | Spec 与领域实现 | 不把强制规则变成可关闭开关 |
| 安装身份、历史来源记录、候选兼容、进程、Ready 和执行结果 | Core/Host 真实业务 owner | 不生成、推断、回填或持久化这些事实 |

“统一”指一条解析与校验路径；各领域仍定义自己的字段含义与合法范围。共同管线只编排这些规则，不把全部业务知识集中到一个万能服务。

## 成熟方案比较

比较关注执行位置、权威、失败、恢复和观测。下列模式提供依据；采用范围取决于 SDable 的 TypeScript 构建与 Rust/Tauri 运行边界。

| 模式及来源 | 执行与权威 | 失败、恢复与观测 | SDable 采用范围及限制 |
| --- | --- | --- | --- |
| [.NET Configuration](https://learn.microsoft.com/en-us/dotnet/core/extensions/configuration) 与 [Options](https://learn.microsoft.com/en-us/dotnet/core/extensions/options) | 按序组合配置来源；相关字段绑定为类型化 Options，消费者依赖所需分组 | 验证可提前到启动；Options 的不同接口明确不同读取/刷新周期，错误由验证边界给出 | 采用来源分层、类型化分组和启用前验证；SDable 将解析提前到构建。固定快照由本产品选择，不声称框架天然不可变；不照搬默认环境变量优先级或热更新模型 |
| [Nest 配置命名空间与直接注入](https://docs.nestjs.com/techniques/configuration#configuration-namespaces) | 工厂集中构造配置，按命名空间/类型向消费者注入 | 自定义配置工厂须承担自己的验证；初始化错误阻止依赖它的装配，修正输入后重新初始化 | 采用窄类型注入和显式装配；复用 Host 构造/state，不引入 Nest，也不让业务代码遍历全局 ConfigService |
| [JSON Schema/Ajv](https://ajv.js.org/guide/getting-started.html) | Schema 声明字段结构，编译后的验证器校验已合并输入 | 返回字段校验错误；默认情况下不改输入，可修正后重验 | 复用仓库已用的成熟验证技术，关闭补默认值、类型强转及删除未知字段；领域来源/公钥语义仍由其 owner 提供 |
| [Tauri 配置扩展](https://v2.tauri.app/develop/configuration-files/#extending-the-configuration) 与 [Updater](https://v2.tauri.app/plugin/updater/) | 平台配置在构建时装配，Updater 继续拥有签名下载和更新 | 平台/更新错误留在原边界，按现有操作重试并投影 | 仅作为有效配置的输出适配器；test 的回环 HTTP 许可随构建固化，production 不启用；不形成第二套环境选择或默认值 |

配置验证采用 Ajv 的非修改模式（`useDefaults=false`、`coerceTypes=false`、`removeAdditional=false`）；依据见 [修改输入的限制](https://ajv.js.org/guide/modifying-data.html)。默认值是显式输入层，未知字段应报错而非被删除。仓库 `packages/service-runtime/src/configuration.ts` 和质量检查已有 Ajv 使用；在 `tooling/build` 声明直接依赖并复用技术，不为了借用验证器反向依赖 Service runtime，也不复用不同业务作用域的 Schema。

.NET 与 Nest 的模式已足以承载当前需求。这里不需要远程配置服务、通用 provider 注册框架、新的 DI 容器或配置热更新状态机。公开资料只证明模式和接口存在；本仓库能否正确适配，仍由本 Change 的实现与验收证明。

## 最小执行模型

```mermaid
flowchart LR
  I["defaults / profile / test.local"] --> R["构建入口：选择、合并、校验"]
  D["领域 Schema 与语义校验"] --> R
  R --> V["已校验的类型化配置"]
  V --> P["清单与发布工具：publishing 分组"]
  V --> A["生成 Host 材料和 Tauri 配置"]
  A --> H["Host 初始化：读取固化材料"]
  H --> T["Tilt / Preview 配置"]
  H --> U["Updater 配置"]
  H --> C["Connector 配置"]
```

1. 最外层 SDable 入口一次选择环境，加载受支持输入，按已声明规则合并。输入读取不启动服务、不下载材料，也不查询业务状态。
2. 管线调用领域结构和语义验证，读取已声明的公开验签材料，产生有效配置及仅供构建诊断的字段来源信息。失败结束本次生成，不启用消费者。
3. 同一有效结果提供构建工具所需分组，并生成 Host 嵌入材料和平台配置。只有 Host 所需的非秘密分组进入 App；publishing 不注入 Host。
4. Host 只对嵌入材料作类型解码，拒绝缺失或不合法的生成物；不重新读取 profile、合并或补默认值。现有初始化边界把窄配置分组交给各模块，Core 不反向依赖 Host。
5. 消费者执行原有业务并投影结果；来源暂时离线、签名失败、安装中断由对应 owner 处理。有效配置不保证服务在线或候选可安装。

一个只读聚合对象可以在装配代码中名为 `ConfigService`，但业务消费者只获得所需的强类型分组，而非全局查找服务或字符串键访问器。其名称不是 Spec 要求，也没有独立业务生命周期。TypeScript 输出契约形状与 Rust 类型解码使用同一份生成材料作边界测试；Rust 不维护第二份 profile 默认值或来源优先级。

## 输入、默认值与确定性校验

首版使用以下文件来源。将来替换受支持的来源适配器时，仍要经过相同合并与验证边界；这一隔离要求不授权现在预建远程配置能力。

```text
config/defaults.json
config/environments/test.json
config/environments/production.json
config/environments/test.local.json  # Git 忽略，仅 test
```

解析顺序为 defaults → 所选环境 → 合法的 test.local。同名对象成员分层覆盖，数组整体替换，标量类型必须符合领域契约；不以 null 猜测删除或恢复默认值。defaults 仅含环境无关值，不含测试 URL、公钥来源或个人路径；具体默认值只在这里定义一次，Schema 与调用方不另藏默认值。

领域契约声明必填/条件必填、类型、范围及允许本机覆盖的字段。未知字段、缺项、错误类型、越界时限和不合环境的来源拒绝。公钥必须可读且符合现有格式，只有公开材料被嵌入。相对路径以仓库根为基准；同一环境、声明输入、根目录和所引用材料不变时，结果不受调用 cwd、终端变量或加载先后以外的偶然状态影响。

production 不读取 test.local，不支持 production.local；缺少真实生产输入时保留缺项而不是填占位地址。test.local 仅允许登记的本机目录、回环主机/端口及测试发布位置，不改变环境、签名规则或生产值。结构、公钥与来源规则可离线校验；构建不探测服务在线状态，不要求自身更新候选已生成。

各字段的具体首批 owner、默认值和消费者见 [迁移清单](migration.md)。新增字段只有在存在当前配置方、真实消费者、独立处理需求和失败验收时才进入契约。

## 生效策略与构建传递

以下规则是 SDable 的明确产品策略，独立于所借鉴的框架：

- 受支持入口接受 `--env test|production` 及 `--env=value`；最外层未给出时选择 test，子步骤继承已解析上下文。CI、NODE_ENV 和 Rust debug/release 不选择应用环境。
- 缺值、非法值、不同环境重复或父子冲突在产物生成前拒绝；同值重复可归一。参数由 SDable 入口消费，向其他工具传其支持的原生参数。
- 应用配置在构建时固化，Host 在初始化时读取只读快照。第一版没有运行时覆盖、环境切换或热更新；Finder 启动不依赖终端变量或仓库文件。
- 内部构建必须接收已选上下文；绕过支持入口且缺少当前配置时失败，不复用上次生成物或再次默认 test。
- 有效配置内容及环境进入既有构建输入摘要。沿用 build owner、writer lease、缓存与输出发布机制，隔离包含配置的生成物和暂存；同环境改值与切环境都重建受影响输出。环境无关材料身份不变时允许复用。

这些输入只影响明确允许配置的行为。目录大小、材料身份、协议、安全归档和必须验签仍是领域不变量；不同模块的时限不因统一解析而被合并为一个值。

## 诊断与恢复

最早可控边界是配置生成：缺项、结构错误、非法覆盖或公开材料读取失败在此形成稳定身份与诊断，至少定位环境、字段和来源。原始输入值和秘密不出现在错误回显中。上层保留错误类型；Host 投影、命令响应与 UI 从所属错误封装取得允许信息，不重新猜测身份。

配置失败不留下能被当作完成结果消费的材料；沿用现有生成物提交边界。修正输入后显式重建。完整 App 缺少或损坏嵌入配置时初始化失败，不启用依赖它的消费者，也不读取外部文件补救。运行中的来源或安装失败则由业务 owner 保留已有有效安装并允许显式重试；配置层不启动业务、不修复数据、不重放操作。

只读投影区分“配置为何值”与“该来源是否已验证可用”。Settings 只展示 Host 允许字段，不能把默认值、历史来源或未知验证状态推断成实际安装与兼容事实。

## 领域策略和迁移验收

关联 delta 继续拥有具体来源和业务规则：受管组件 test 使用本机 file、production 使用 HTTPS；updater 的回环来源、显式禁用及独立签名；Connector 的目录包/标签/检查间隔注入、production 官方 npm 与 test 本机 Registry。已选来源失败不降级；实际包与依赖地址必须符合环境，追溯 URL 保持原义。配置只提供输入，选择和验证仍由相应 owner 执行。

本机准备由 [release-verification delta](specs/release-verification/spec.md) 定义，采用成熟 npm Registry 并显式关闭运行验证期代理；不属于配置解析。正式发布仍按生产构建、签名、最终产物检查、上传、实际回读、更新索引的次序执行。索引推进前失败不改索引；Connector stable 更新结果未知时，由其发布差量要求先回读 npm 确认实际指向。

[迁移清单](migration.md) 规定先删除旧入口再接入新输入；[tasks](tasks.md) 按依赖和文件 owner 分批；[coverage](coverage.md) 证明确定性、拒绝、注入隔离和原有业务闭环。Tilt 缺项须在构建边界可定位，合法本机配置须经原生安装验证，二者共同证明该案例已由配置契约解决。

配置架构先保留原 35 个 Proposed Scenario 并增加三项架构场景；init 随后替换两个旧来源场景为固定 npm 目录与历史隔离，总计仍为 38 个。Current 的完整 MODIFIED Requirement 继续保留原场景。相关 Connector 条款共同验收后收口；本轮文档检查不替代实现、原生、真实 Agent 或发布证明。

## 本轮实现映射

- `tooling/build/src/application-configuration*.ts` 持有输入类型、非修改式 Schema、来源/公钥语义及唯一解析；错误包含环境、字段、声明来源和稳定原因，不回显原值。
- `application-build-context.ts` 复用 build owner，将 Host、Tauri 与完整构建上下文在同一个暂存目录准备后原子发布；路径以环境和有效配置摘要隔离。内部上下文只传构建材料，原生运行不读取这些变量。Catalog 冻结这三份生成物，并把子步骤传输指向冻结副本，避免读取原工作区后续变化。
- Desktop 的启动、初始化、worker 和恢复装配边界读取同一嵌入快照，再传给 delivery、updater 与 Connector；这些独立入口均不重新加载 profile。Settings 通过 Host 的非秘密 projection 读取当前环境和来源。
- Connector 的 Host owner 持有统一目录检查与精确候选；界面确认当前 token，安装前及提交前复核所选条目与适用基础，再通过同一 Node owner 向所选 npm 的真实解析器提供单一完整元数据，使用 offline 与 git:false 阻止解析阶段的外部获取，校验实际 lock、按原 SRI 验证精确归档并执行 clean installation。未选历史版本与 optional peer 不另行组成必需闭包；配置层不取得安装生命周期。候选保持运行期状态，历史安装支持记录及来源文件按原字节与原义保留。
- HTTP 下载通过成熟客户端的逐跳策略检查实际目标；组件与 Updater 共用环境约束，来源判定不只停在清单字段。
- 显式本机准备使用 Verdaccio，不实现新的 Registry 协议；上游准备、npm 数据目录、App 安装与真实 Agent 验收仍分属不同执行步骤。

以上映射说明已落地的执行边界。单元、浏览器和本机 Registry 的实际结果见 [验证记录](verification.md)，它们不代替原生签名 App、真实 Agent 或生产发布证据。
