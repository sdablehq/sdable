# 交付物、内部包与工作区设计

## Context

本设计记录已确认方向和实施边界；实际结果见 [验证记录](verification.md)。当前仍由外部工具执行 manual-governed 开发；文件、测试或 commit 不代表 SDable Definition 确认、Ready、Human Accept 或发布。

工程设计不拥有新的安装或连接语义。Tilt 与 Connector 的产品变化分别以 [Tilt delta](../deliver-managed-components/specs/managed-component-delivery/spec.md) 和 [Connector delta](../bind-codex-connector-to-sdable-release/specs/agent-connection/spec.md) 为唯一 Proposed 来源。

## 交付物与版本责任

| 交付物 | 版本责任 | 交付载体与消费者 | 发布方式 |
| --- | --- | --- | --- |
| SDable App | App 产品版本 | 签名 App/DMG 与更新制品，供 Human 安装 | 多种格式共用一次 App 发布；Host、前端、MCP sidecar、prompts 与 OpenSpec 资源属于 App |
| Web Preview | Web 自身产品版本 | 平台归档与签名 Catalog，供 Host 显式安装 | 独立构建、验证和发布 |
| Tauri Preview | Tauri 自身产品版本 | 平台归档与签名 Catalog，供 Host 显式安装 | 独立构建、验证和发布；不要求同步改变 Web/App 版本 |
| Tilt | 固定上游版本、平台及实际资产摘要 | 上游二进制及许可证；受管来源条目绑定其精确材料 | 独立分发并跨 App 复用；不因 App 发版复制字节或创造 SDable 产品版本 |
| Codex Connector | SDable 派生包版本，保留上游版本与补丁来源 | 精确版本 npm 包，供 Host 按 Agent 显式安装 | 独立构建和兼容验证；本地制品与安装不代表 npm 已公开发布 |
| Claude 等 Managed Connector | 每个 Connector 自己的上游或 SDable 派生包版本 | 优先复用已验证的上游 npm 制品；确需修改才维护派生包 | 每 Agent 独立选择精确候选，不联动成全量 Connector 包 |

不为原生 ACP Agent 凭空制造 Connector 制品。Claude Connector 已有实际目录项，应纳入验收；其他 Connector 仅在存在真实生产者与消费者时接入。Cua、浏览器、OpenSpec 等当前嵌入材料由实际产品拥有，不能仅因拥有上游版本就自动增加独立 SDable 发布单元。

Tilt 的体积收益来自相同版本/平台资产在多个 App 发布间重用。Connector 的独立性来自客户端变化时可以单独交付兼容修复。二者分别保留已有的交付与协议责任，不统一成新的下载框架。

## 首次设计时的问题清单

| 组 | 现象与触发 | 根因及证据 | 责任与处理 |
| --- | --- | --- | --- |
| 构建输入权威重复 | 新输入漏登发布映射；Tauri 打包要求 Codex 准备 | [根 package](../../../package.json)、[现有 pnpm 配置](../../../pnpm-workspace.yaml)、[Preview 打包](../../../tooling/build/src/package-preview-bundle.ts) 与 [notices 收集](../../../tooling/build/src/stage-third-party-notices.ts) 分别维护目标输入；notices 从根 npm 与 desktop Cargo 出发 | 产品构建目标拥有闭包，发布影响只投影同一依赖事实 |
| 共享层反向依赖产品 | 按现有目录拆包会成环 | [Service entry](../../../packages/service-runtime/src/dispatcher.ts) 导入 Tauri types/provider；[Tauri provider](../../../previews/tauri/src/provider.ts) 反向使用 Service 模块 | 共享包拥有协议分派与领域 API；具体 adapter 与进程入口归产品组合层 |
| 输出与许可证边界混用 | App/Tauri 复用 notices 输出位置；Preview 准备未装入归档的 Tilt/OpenSpec/Codex | 上述 packager/notices 及 [App runtime 构建](../../../apps/desktop/scripts/build-app-runtime.ts) | 目标私有 staging/notices；共享算法复用，目标输入不共用全仓库列表 |
| 发布路由遗漏删除 | 删除生产文件未进入既有影响计算 | [现有检查器](../../../scripts/check-release-framework.ts) 的 changedPaths 使用 ACMRT | 替换影响入口时包含新增、修改、删除与 rename 两端；不单独补一份删除路径映射 |
| 既有候选阻塞 | 0.1.1 归档含 cua-sdk，Host 仍要求旧 cua-transport | [本轮记录保留的既有证据](verification.md) | 保留失败；源码修复不属于本轮设计。本问题须在后续实际产物验收前按其 owner 收束 |

本轮不继续调查无关缺陷，不用新的 Spec 声明消除既有失败。

## 最小包边界

以下是实施采用的包/目标边界。内部“公共”指跨产品复用，不表示发布公共 SDK。

| 目标位置与 owner | 内容及现有来源 | 实际消费者、依赖方向 | 输出与发布属性 |
| --- | --- | --- | --- |
| `apps/desktop` / `@sdable/desktop` | 当前 `src`、`src-tauri`、MCP sidecar、App 私有构建与资源 | 依赖共享 contracts、Node primitives、Cargo core；不被 Preview 包反向引用 | pnpm private 产品包；App/DMG；MCP 是包内 sidecar，不单独发版 |
| `previews/web` / `@sdable/preview-web` | Swift preview-host、browser owner/capture、Web Service 入口与私有脚本 | 依赖 Service runtime、Preview contracts、所需原生 helper | pnpm private 产品包；Swift 保留 Package.swift；输出 Web 归档 |
| `previews/tauri` / `@sdable/preview-tauri` | provider/worker/CUA adapter、integration Cargo target、Swift helpers、私有脚本 | 依赖 Service runtime、Preview contracts、Cargo core、品牌资源 | pnpm private 产品包；输出 Tauri 归档；native target 继续用 Cargo/Swift |
| `connectors/codex` / `@sdable/codex-acp` | 固定上游源码输入、patch、ContextObservation、许可证及自己的构建 | Host 通过精确制品身份消费；Connector 不 import App 源码 | 形成独立 npm 制品；保留真实上游和派生版本，公开发布权限与执行另行验证 |
| `packages/service-runtime` / `@sdable/service-runtime` | Service 配置/环境/协议分派、共享执行与存储 API、历史读取器 | Web/Tauri；向下依赖 Node primitives，不 import 任一产品 adapter | private；通过公开 exports 被产品组合；没有独立用户安装或公共版本承诺 |
| `packages/node-operations` / `@sdable/node-operations` | 已被 runtime/build/quality 共用的 publication、writer lease 与 error diagnostics | Service、Tauri、构建工具、quality；只拥有文件操作/租约与错误传递机制 | private；不含 Service 状态、Host process authority 或具体发布策略；原生 writer-lock helper 仍由 Cargo owner 生产 |
| `packages/preview-contracts` / `@sdable/preview-contracts` | 跨 App/Web 的 browser protocol，以及 Web/native 工具声明数据 | App UI/Host、Preview、类型生成器；按现有协议分开 exports | private 声明/数据包；Rust 及 Schema 的既有权威保留，不手写第二套 DTO |
| `crates/sdable-core` | 现有 Core、integration 所依赖能力、writer-lock target | App、Tauri integration、实际使用 helper 的目标 | 保留 Cargo 包与 publish=false；本次不拆其领域或存储模型 |
| `tooling/build` / `@sdable/build-tools` | 共享转译、构建输出所有权、签名归档、许可证解析、发布索引生成 | 产品构建与 quality；依赖 Node primitives，不 import 产品业务源码 | private 工程包；产品私有参数及输入留在产品根 |
| `quality` | Catalog/Runner/workbench、集成与 E2E、共享 fixtures | 验证产品与工具；正式产品不依赖 quality 执行代码 | private 工程包；邻近单测随 owner 迁移，集成/E2E 保留此处 |
| `assets/brand` | App 与 Tauri 实际共用的图标及其来源 | App/Tauri 明确资源依赖 | private 资源 owner，可用 workspace package 暴露资源；不发布 npm |
| `third-party/tilt` | 已有固定上游 distribution、摘要、许可证与 notices | Tilt 资产准备/发布目标及 Host 安装器 | 继续为第三方资产 owner，不伪装为自产 npm 库 |

`mcp-tool-result` 保留在 App 所属 sidecar/契约边界；当前没有理由把整个 MCP Host 提炼为公共包。工具 Catalog 以数据及生成输入被消费，不获得额外运行生命周期。没有实际派生代码的 Claude Connector 不创建空源码包，只登记经过验证的制品及支持信息。

`node-operations` 的成立依据是运行代码与工程工具已经共享同一原子提交和错误机制，避免工具包反向依赖 Service 产品层。它不收纳任意 helper；Host 资源登记、process-group、Service operation 和存储语义仍由原领域拥有。该底层包的编译直接使用第三方编译工具，不反向依赖 `build-tools` 造成 devDependency 环。writer lease 当前依赖相邻的 native helper；迁移后由产品组合层/构建工具传入已生产 helper 的路径，或由归档布局保留相邻资源。底层不得自行寻找仓库或反向调用 build-tools 编译 helper。验收须在工作树外实际获取和释放租约，并验证 helper 缺失时明确拒绝。

## 依赖方向与 Service 循环的收束

以消费者指向依赖：

```text
desktop       -> preview-contracts、node-operations、sdable-core
preview-web   -> service-runtime、preview-contracts、Web Swift target
preview-tauri -> service-runtime、preview-contracts、integration、品牌资源
service-runtime -> node-operations
integration   -> sdable-core
build-tools   -> node-operations
quality       -> 被验证的产品/共享包/工程工具
```

Cargo helper 是产品的构建资源输入，不是把 core 的源码另写一份 TS 依赖图。MCP、OpenSpec 等 App 私有 sidecar/资源由 App 根装配。

Service 请求解析、协议验证与公共 action 分派保留一个共享实现。各产品入口仅组合自己支持的 adapter；Tauri 专属能力和 CUA 类型由 Tauri owner 提供。共享接口定义在 Service owner，Provider 实现该接口，不让共享模块动态导入产品路径。Web 原生/container 执行仅由 Web 消费的部分归 Web；共享存储、配置及 Host 资源客户端保持单一实现。

产品私有入口不复制公共协议规则。打包采用明确入口和其依赖闭包；必须显式保留动态入口、native helper、协议声明、历史 decoder 等非静态 import 资源。历史 payload、冻结审计字段及读取/转换/失败恢复语义保持；不以 owner 源码字节相等作为门禁。正式归档的入口位置和协议保持既有契约，除非另有对应产品 delta。

## 目标目录

```text
apps/desktop/
  package.json, tsconfig*.json, src/, host/, sidecars/, resources/, scripts/
previews/web/
  package.json, tsconfig*.json, src/, native/, scripts/
previews/tauri/
  package.json, tsconfig*.json, src/, integration/, native/, scripts/
connectors/codex/
  package.json, tsconfig*.json, src/, upstream/, scripts/
packages/{service-runtime,node-operations,preview-contracts}/
  package.json, tsconfig*.json, src/
crates/sdable-core/
tooling/build/
assets/brand/
third-party/tilt/
quality/
openspec/
docs/
package.json, pnpm-workspace.yaml, pnpm-lock.yaml, Cargo.toml, Cargo.lock
```

这是一次性的目标布局说明，不是供发布检查读取的路径映射。根 package 保持 private，仅提供工作区级命令；产品运行依赖归所属 package。pnpm 用 workspace 声明包依赖；TS 按浏览器、Node、测试执行环境设包内项目，并保留共同严格基线。需要跨包编译输出的库使用 project references/composite；Vite 前端仍由 Vite 构建，TS 不承担 native 资源或发布图职责。

Cargo workspace 根集中登记成员，成员源码归各 owner；Swift manifest 留在对应 native target。不为了统一外观把 Rust/Swift 源码强制改成 npm runtime 库。

## 构建输入与工程工具

每个产品根直接拥有版本、源码、私有脚本、静态资源、native target 和发布输出。包内新文件按所属包及编译/打包入口自然进入相应检查，不再登记“文件 → 发布产品”。

原生目标与外部资产引用只登记目标身份、manifest 或制品身份，不枚举其源码文件。构建、许可证、发布影响共同读取这些声明；原生内部依赖分别取 Cargo metadata、Swift manifest/resolution，JS 依赖取 pnpm/package manifest。Tauri 目前裸 `swiftc` 编译的 process-path/indicator 应先收为产品内明确的 Swift target（可用 Package.swift），由该 target 拥有源码、Info.plist、资源和链接参数；适配器读取目标声明，不另建全局文件归属表。跨工具链只做当前实际目标的薄适配，不建立通用调度器、运行时注册表或第二份依赖库。

目标产物与 `staging`、`notices`、临时输出按产品隔离。共享下载缓存可以复用不可变字节，不能共用可变的目标装配目录。许可证收集从实际交付模块和 native 目标闭包出发，保留静态嵌入、动态装载、可选的平台材料及必要 notices；不得为了减少体积删除实际所需来源/许可，也不得要求未交付的其他产品先构建。

错误处理保留原身份与 handling_failed；准备、签名、许可证或资源验证失败不得发布半成品。App/Core 的治理状态、运行占用、权限及存储版本不在本工程重组中改变。

## 发布流程与影响计算

1. 产品代码及资源先经过对应目标构建、受影响验证与制品内容检查。共享包没有单独的 Human 安装动作；它的变化进入实际消费者的验证集合。
2. Git 变更按包根定位；删除和 rename 的来源端使用基线提交中的包归属，目标端使用当前归属。取实际依赖的消费者闭包，分别说明代码、构建工具或资源导致的影响。未知生产输入必须明确失败；文档等仓库治理材料采用目录职责，不给每篇文档登记发布单元。
3. JS 用 pnpm 原生包关系；Rust/Swift 用原生 manifest 与解析图；混合产品只登记真实 native target 和资源引用。共享锁文件无法可靠收窄时，可以明确保守验证全部相关消费者，不能静默漏掉。
4. 发布意图仍按产品表达，不按文件表达。沿用现有按单元的发布意图机制时，声明位于产品根并由上述影响结果核对，不再依赖 `release/units` 中的伪源码目录引流。受影响消费者形成验证集合，本次明确选择的产品形成发布集合；前者可以大于后者。删除现有 missing/extra 的双向等值门禁，不能强迫共享包一次变化导致所有消费者发版；被选发布产品仍须完成其全部输入和验证。
5. 保留 Release Please 的版本、changelog、独立 Release PR 和 tag 编排责任，配置根改为实际产品根；产品级变更声明承接共享包变化。不能假设改几个目录名就让 Release Please 自动理解所有 Cargo/Swift 关系。批次 C 须通过实际 dry-run 证明共享变更只为选定产品生成版本/changelog/Release PR，并保留原 tag 身份；不能只验证影响列表。版本只有一个产品 owner，App 的 Cargo/Tauri 镜像由此同步，Web/Tauri 不再共写一个候选版本 JSON。
6. App/Web/Tauri 产物沿用各自签名与校验；资产成功上传并回读核验后才更新目录或 updater 索引。失败保持旧可用索引；不得以本地生成替代远端可读验证。
7. Codex 的独立 npm 包保留上游来源、补丁和许可证，发布唯一版本后再进入经验证的支持目录。Host 显式选择精确候选，不执行每次运行都漂移的 latest。使用私有 workspace 库的 Connector 必须将其必需代码装入制品；不能发布依赖不可获取私有包的 npm 包。
8. Tilt 发布复用精确上游资产与签名来源条目；同一资产可被多个 App 支持范围引用。远端已有相同摘要时复用，不重复上传副本。当前 App 的内置 Tilt 路径只有在该独立安装 delta 验收成立后才能退出。
9. 最终删除 `release/impact-rules.json`、逐路径分类器、对应测试与旧路由入口；保留有职责的版本/签名/发布意图检查。新旧实现不同时作为有效发布门禁。保留原脚本命令名仅可作为一次调用新 owner 的入口，不保留旧规则执行或静默回退。

## 有限批次与所有权

| 批次 | 唯一责任与先后关系 | 收束依据 |
| --- | --- | --- |
| A：共享底层与 Service 接口 | 同一 owner 先收敛 node-operations、contracts、Service adapter 依赖，随后迁移两个产品调用方 | 无包循环；历史 payload 与读取语义保持；helper 定位/租约在工作树外验证；两产品入口分别执行 |
| B：产品工作区与构建输入 | 主协调者拥有根 workspace/Cargo/TS 配置；产品 owner 迁移各自私有代码和资源 | 独立、工作树外可执行构建；App/Web/Tauri staging 与 notices 隔离 |
| C：发布依赖替换 | 共享发布 owner 将版本与意图归产品根，接通原生目标薄适配；随后同批删除旧映射及门禁 | 删除/rename、共享依赖、资源及锁文件影响正确；零旧规则执行；不修改基线失败断言制造通过 |
| D：Connector 独立载体 | 由 Connector Change 拥有；先 Codex 的真实最小闭环，再验证现有 Claude 上游制品路径 | npm 制品离开仓库可用；App 不升级时显式更新；真实 Agent 连接/Turn、失败保留与忙碌拒绝 |
| E：Tilt 资产独立分发 | 由 Tilt Change 拥有；与 C/D 的共享安装文件不并行修改 | 资产跨 App 复用；缺失引导、显式安装、真实 Service 启动与占用保护；删除内置路径 |
| F：整体回归与收口 | 主协调者汇总 Current/Proposed/代码/coverage 及工程证据 | 当前支持的原生 App、两个 Preview 与真实 Agent 路径；正式产物隔离；最后分别决定 Current 推广及实际发布 |

A/B/C 保持产品行为。D/E 为已有 delta 的独立实施边界，不能借目录迁移先改变运行时事实。每批只暂存本批拥有的文件，并遵守单文件职责门禁；共同接口完成后才允许无冲突调用方并行。

## 成熟方案与采用范围

- [pnpm workspace](https://pnpm.io/workspaces) 提供本地 package 与 workspace 依赖；采用其包边界，避免再造包管理器。
- [pnpm filtering](https://pnpm.io/filtering) 提供依赖/消费者选择；仅覆盖其实际可见的 JS 工作区，不冒称覆盖 native 输入。
- [TypeScript project references](https://www.typescriptlang.org/docs/handbook/project-references.html) 负责 TS 项目及编译输出；不把 noEmit 的根检查列表当发布依赖图。
- [Cargo metadata](https://doc.rust-lang.org/cargo/commands/cargo-metadata.html) 提供 target/feature 范围内的原生包关系；使用其事实，不解析源码猜依赖。
- [Release Please manifest](https://github.com/googleapis/release-please/blob/main/docs/manifest-releaser.md) 按真实包目录编排独立发布；保留既有版本/tag 投入，不因本次重组额外引入另一套版本工具。
- [ACP Registry 分发格式](https://github.com/agentclientprotocol/registry/blob/main/FORMAT.md) 已支持 npm 与平台制品；沿用标准载体，兼容验证仍由真实 Host/客户端证据承担。

不依赖文档中新版本独有选项。实施前锁定仓库实际 pnpm/TS 版本并验证上述标准功能；本轮不升级工具链、不增加 Nx/Turborepo 或通用跨语言图引擎。

## 未完成边界

本设计不证明 npm scope/权限、公开仓库、CDN、签名发布或支持目录远端已经就绪；这些只在实际发布批次记录。真实客户端兼容范围目前不得从版本号推导。首次 0.1.1 Registry 安装失败及旧 release gate 结果保留，后续修复、通过结果和剩余失败见验证记录。

## 实施时的材料声明收束

Host 两处必需文件列表是 Tauri `cua-transport` 漂移的共同原因。产品装配根据实际编译闭包、显式原生目标和动态资源产出归档内 `bundle-materials.json`，沿用原归档签名绑定其字节；不改变外层 Catalog 签名或 InstalledManifest 字段。Host 安装与读取共用声明验证器，领域协议检查仍独立保留。无声明历史材料不补默认值且保持原记录；新增准入与显式新版恢复由 `deliver-managed-components` 的 delta 定义。
