# 首批配置迁移与验收清单

状态：Proposed。本文记录现有边界与实施次序，行为权威见各 capability delta；不把故障现场或拟议字段名提升为另一份产品 Spec。首批范围保持不变。本轮已实现配置生产、装配、领域消费者和显式本机准备；运行结果及尚缺的原生、真实 Agent、生产证据见 [验证记录](verification.md)。

## 有边界的问题归集

共同原因是来源、默认值和校验分散到消费点；配置应在统一生产与装配边界形成后再进入各模块。以下表现归为同一配置缺口，业务 owner 的安装和恢复合约继续保留。

| 表现与触发 | 已确认位置 | 责任与迁移验收 |
| --- | --- | --- |
| Tilt 未给出 Catalog 时到下载前才失败 | `apps/desktop/host/src/managed_tilt.rs` | 配置生成拒绝缺项并定位字段；合法配置经 Host 注入后真实安装 |
| Preview 自有运行/编译变量和个人默认文件 | `apps/desktop/host/src/preview_bundle.rs`、`preview-bundle-catalog-url.txt` | 删除旧优先级和文件入口；从 Finder 启动仍消费固化来源 |
| App 更新入口与包地址分别固定 | `apps/desktop/scripts/prepare-app-update-config.ts`、`prepare-app-update-manifest.ts` | 同一有效配置生成平台配置与实际包 URL；真实签名更新验证 |
| Preview 清单包地址固定 | `tooling/build/src/prepare-preview-release-catalog.ts` | 发布位置来自环境配置；实际安装地址与所选环境一致 |
| Connector 检查和安装分别固定 Registry | `apps/desktop/host/src/agent_connectors/candidates.rs`、`agent_connectors.rs` | 同一分组驱动检查、安装和依赖；本机请求记录及真实 Agent 证明 |
| 下载及更新可调时限在调用点定义 | `managed_component_delivery.rs`、`commands/app_update.rs` | 使用各 owner 的时限分组；保留原默认值并验证超时与重试 |

### 实现复核追加：实际 HTTP 来源

同一来源规则还必须覆盖 HTTP 重定向，不能只校验起始 URL、清单和 lockfile。完全本机 recorder 已确认：Updater 默认 reqwest、组件 curl 的 HTTPS Location、npm 的 metadata/tarball Location 均可能跳到禁止目标；npm lockfile 仍可保留合法的初始 Registry URL。该问题归入本表同一来源边界，尚未据此扩大到其他网络功能。

成熟方案比较：Updater 的 `configure_client` 会同时作用于检查和归档下载，reqwest custom redirect policy 可在发送下一跳前复用环境谓词并保留其默认跳数限制；curl 的协议限制不能表达目标主机边界，优先复用同一成熟 HTTP client，而不是新写一套重定向执行器。npm CLI 和 npm-registry-fetch 当前没有透传可用的 redirect 拒绝选项，不能用未知 `npm_config` 或事后 URL 校验声称安全；正在验证 make-fetch-happen 的标准 HTTP 缓存与 redirect 模式，再让 npm 离线完成既有解析/安装的最小适配。统一方案和最后执行结果在验证记录补齐。

本表不授权顺带修复其他安装、服务启动或持久化问题。若实施发现关联边界的新证据，先更新归集与方案；无关问题仅记录报告。

## 首批字段与实际消费者

这些字段已由 `application-configuration-types.ts`、Schema 和领域校验实现。字段语义由领域 owner 定义，公共解析管线调用其校验；具体默认值只在公共输入层维护。

| 声明字段 | 配置方与初值 | 消费者与合法范围 |
| --- | --- | --- |
| `delivery.tilt.catalogUrl`、`delivery.preview.catalogUrl` | 环境必填，无公共 URL 默认值 | Tilt、Web/Tauri Preview；test 本机 file，production 非回环 HTTPS |
| `delivery.publicKeyFile` | profile 引用现有组件公钥，不轮换 | 共同组件验签；构建读入有效公开材料，不能关闭验签 |
| `delivery.connectTimeoutSeconds` | defaults 保持 15 秒 | 共同下载器；正整数且不大于请求总时限 |
| `delivery.requestTimeoutSeconds` | defaults 保持 120 秒 | 传输层总时限与外层进程超时共同派生；不持有两套默认值 |
| `updater.enabled` | 每个 profile 显式布尔值 | Host 动作与投影；false 不发起更新请求，不能冒充检查成功 |
| `updater.endpoint`、`updater.publicKeyFile` | enabled 时必填 | Tauri updater；test 回环 HTTP/HTTPS，production 非回环 HTTPS，更新签名独立 |
| `updater.requestTimeoutSeconds` | defaults 保持 300 秒 | updater builder；正整数，独立于组件下载时限 |
| `connectors.catalogPackage`、`connectors.catalogTag` | 两环境同为 `@sdable/connector-catalog`、`stable`，当前无其他通道 | Host 数据目录解析；不接受普通用户覆盖或旧来源记忆 |
| `connectors.checkIntervalSeconds` | defaults 为 21600 秒，只在此定义 | Host Connector 定期及过期检查；正整数并可转为有界 Duration，不由页面另设定时器 |
| `connectors.npmRegistry` | production 为 `https://registry.npmjs.org/`；test 为必填本机 Registry | 目录、Connector 元数据、完整性、精确包及依赖共用；test 回环，生产不向本机回退 |
| `publishing` 中各制品下载位置和公开发布归属 | 环境与发布单元共同确定 | Tilt/Preview Catalog、更新清单、Connector 及目录数据包生产者；只供构建工具，不嵌入 Host，实际 npm 发布/标签权限在平台管理 |

时限以秒表示，必须可无损转为对应执行器的有界 Duration；溢出、非整数、零、负值及连接时限大于总时限在配置边界拒绝。版本、平台、大小、摘要与签名继续从产品声明和真实材料产生，不要求 Agent 再填一套，也不因环境名而改变不可变材料身份。

## 构建与分组注入接线

| 边界与文件 owner | 生产者 → 消费者 | 迁移动作 |
| --- | --- | --- |
| 配置契约/构建工具 | `config/`、`tooling/build` → 产品构建入口 | 先建字段契约、分层解析、Ajv 结构校验、领域语义校验和窄输出类型 |
| 产品入口与构建 owner | 根/workspace 脚本 → 原生编译、打包、清单生成 | 一次选环境并传递；把有效内容加入既有缓存输入和输出所有权 |
| Desktop 初始化 | 生成材料 → Host/Tauri → 模块构造 | Host 只作类型解码并注入所需分组；平台配置来自相同有效结果 |
| 各交付消费者 | 配置分组 → 下载、更新、Connector | 按批删除旧读取和私有默认值，再接入输入；继续使用原业务状态和错误通路 |
| Settings | Host 安全投影 → 既有界面区域 | 只读环境、有效来源、未知验证状态与禁用原因 |
| 交付准备/CI | 选定发布单元 → 本机材料或正式制品与索引 | 准备独立显式执行；正式 CI 固定 production 并实际回读 |

入口范围包括根与产品 workspace 的 dev/build、tauri dev/build、App/DMG 打包、Web/Tauri Preview 打包及 Tilt/Connector 制品和清单准备。[pnpm 参数转交](https://pnpm.io/cli/run) 只用于将参数送至 SDable 入口；不把自定义 `--env` 原样塞给 Tauri 等不支持它的工具。

```text
pnpm build                        -> test
pnpm build --env production       -> production
pnpm package:app --env=production -> production
pnpm package:dmg --env production -> production
pnpm tauri dev                   -> test
```

## 必须保持的领域规则

- 受管组件清单与实际归档同环境；本机也执行真实签名、大小/摘要、协议和平台检查。许可证与上游出处 URL 不作为下载位置改写。
- Connector 从注入 Registry 解析统一目录数据包的 stable 标签，再验证精确版本与归档。production 使用官方 npm；test 使用本机同名包，不接受来源输入，不使用 packaged 或旧记忆回退。
- 旧来源选择/记忆读写退出运行流程；旧快照不转换成新配置，已安装支持记录和出处原字节保留。当前来源投影来自注入配置及实际读取结果，不能把历史记录显示为有效来源。
- npm 检查、精确安装与依赖下载使用同一 Registry，实际 tarball/依赖地址也受环境约束；不改用户全局 npm 配置。
- App 更新禁用可明确投影；启用时保留独立公钥和停止、持久化、连接关闭、安装、重启门禁。
- 失败保留原有效安装，业务 owner 允许显式重试。历史快照、已安装身份、用户数据、Service 冻结值和 provenance 原样保留；第一版无持久格式变更。若后续确需变更，先修订本 Change 并遵循 storage-compatibility。

## 本机准备和生产发布

本机准备复用现有装配，生成 Tilt、Web/Tauri Preview、Connector、同名 npm 目录数据包和完整依赖闭包及真实签名组件目录；需验证更新时另备版本可区分的签名候选与回环服务。采用 [Verdaccio 的标准 Registry 与 uplinks 控制](https://www.verdaccio.org/docs/uplinks/)，不自建 npm 协议。准备可受控获取缺失上游材料；准备后的交付验证关闭远端代理，缺包报错。准备期联网、实际交付来源、Agent 模型服务请求分别记录，不能把组件本机交付称为整个 Agent 完全离线。

普通构建和 App 启动只消费配置，不准备材料、安装可选组件或拉起本机来源服务。准备失败保留阶段并可显式重试；来源停止不让此前有效安装失效。

正式 CI 对选定单元固定 `--env production`：校验配置 → 构建/签名 → 检查最终产物 → 上传版本化制品 → 真实回读 → 更新索引。失败保留旧索引。已新增手动触发的 `.github/workflows/production-build.yml`，固定 production、检查输入并保存待审查 DMG；尚未执行真实 CI。production profile 刻意保留未确认的来源缺项，不能生成正式 App；App 更新暂显式禁用。生产地址、远端账户、权限与凭据未在此轮确认，上传、真实回读与索引更新仍是外部待验步骤，不能以本地清单生成替代发布证明。

## 替换次序与零残留

先完成共享配置契约，再按消费者批次迁移。每批先删除其旧实现和可达入口，然后接入类型化输入；不增加过渡双读或静默兼容：

- `SDABLE_TILT_CATALOG_URL`、`SDABLE_PREVIEW_BUNDLE_CATALOG_URL` 的模块级运行/编译读取；
- 提交的个人本地默认文件及其可达读取路径；
- 消费点固定更新/归档下载地址、重复 npm Registry 和可调时限默认值；
- Connector 的 `defaultSupportSources` 拟议字段、显式 URL/packaged 参数、来源选择/记忆读写、旧候选选择控件和 mutable catalog 运行入口；
- 对旧读取路径的测试装配及相冲突的 active 设计表述。

相同文本可能是历史证据、上游出处、许可证或退出检查的测试输入；零残留检查针对有效入口，不删除这些真实历史含义。私钥受限注入、内部构建材料传递及范围外变量保留原责任。

每批以成功、拒绝和恢复验证收束，并在统一 Catalog 登记最小 Scenario 测试。最终需原生 Finder 启动、实际本机交付、历史重开、真实 Agent 与生产发布证据；仅删除字符串或通过配置单测不足以完成迁移。

## 本轮实施入口与使用边界

`pnpm local-delivery:registry` 显式运行无 uplink 的 Verdaccio；`pnpm local-delivery:prepare` 校验既有签名 Tilt/Web/Tauri Catalog 与归档、准备 Connector 依赖闭包，向本机 Registry 发布同名目录数据包并更新 stable 标签，随后原子替换组件目录索引。这些命令互不自动启动，App 启动也不调用它们。

准备入口可用 `--tilt-catalog`、`--web-catalog`、`--tauri-catalog` 指定已经签名的材料，使用 `--codex-tarball`、`--claude-tarball` 提供待发布的精确 Connector 包。只有显式 `--allow-upstream --upstream-registry HTTPS --registry-userconfig FILE` 允许准备期访问上游；私有配置内容不进入生成配置或报告。默认目录见 test profile。本轮真实 Verdaccio 验证使用临时 fixture 包与依赖，不代表真实 Connector 的 Agent 验收。

`updater.enabled=true` 的 App 候选需要独立签名材料与回环服务；普通组件准备明确拒绝代为生成它。尚未执行真实 Finder 启动、正式组件材料装配、真实 Agent 或 App 更新。原有产品版本、公钥、签名 payload、历史 support snapshot 和安装身份未迁移。

准备入口与 Host 共用 apps/desktop/sidecars/npm/registry-operation.ts，Host 嵌入共同 runtime owner 构建的脚本并用选定 Node 执行。它从所选 npm 发行包加载同版本 Pacote/Arborist 与 npm 自身的 ci lock 校验；不读取用户 npm CLI 配置，不换用其他 npm。主候选保持 SHA-512 契约，依赖按 lock 声明的 SRI 验证实际归档字节，不能比较不同算法的摘要文本。Registry 的无 uplink 配置属于本机运行边界，不构成通用网络隔离器。

## 实际请求来源的统一收口

本轮请求记录器证明了同一根因的三种表现：组件 curl 的 HTTPS 重定向可落到回环 HTTPS；Updater 默认客户端可从合法入口重定向到环境外地址；npm 在解析或下载时可跟随 Registry 元数据、归档的重定向。只检查入口或事后 lockfile 无法证明实际下载来源。复现材料记录在本轮 verification，不扩展到来源配置以外的网络隔离。

修复分为两个 owner：Host 的共用 HTTP 策略在 reqwest 每次重定向前复用环境判定，并保持成熟客户端的跳数、TLS、连接与总请求时限；Updater 通过插件已有 configure_client 接口消费同一策略。Connector 的 Node owner 通过公开 packumentCache 向所选 npm 提供按需取得的同一份完整 Registry 元数据；实际 HTTP 请求由 make-fetch-happen 拒绝重定向并装入本次私有缓存。npm 的版本与依赖解析使用 offline 和真正的 Boolean git:false，实际选中的 lock 通过同源与 SRI 验证后才获取精确归档，再执行同版本 npm 的 clean installation 语义。准备入口和 Host 复用同一实现，显式上游准备仍单独记录。

实现采用 make-fetch-happen 14.0.3、npm-package-arg 12.0.2 与 ssri 12.0.0 的公开完整性接口，保持现有 Node 支持边界；所选 npm 的内部 ci 适配器不可加载时明确拒绝，不静默改用其他实现。完整与精简 packument cache key 指向同一次已取得的完整材料，不再分别下载表示或遍历范围内的全部历史版本；optional peer 缺失由 npm 按自身语义处理。更新通知、审计、脚本与资助请求关闭。依赖声明范围、旧版原型与最终消费者执行结果在 CR 修复记录和 verification 分层记录。

本批验收要求实际目标请求计数：合法请求成功，来源越界时目标为零请求，服务停止或缓存不足明确失败，修复来源后可重试；既有安装与历史快照保持原样。这里不新增来源状态、后台服务或恢复协议。
