# 设计与实施验证记录

本文保留首次设计检查；2026-10-06 的实施与验收进度记录在后半部分。所有结果只证明所列执行边界，不代表 Current 推广、Human Accept、合并或远端发布。

## 首次设计范围

用户确认“先完成设计与 Spec”。修改本工程 Change、Tilt/Connector 两个既有 Proposed Change，并在 owner 初始化 Change 中同步同一 Tilt 缺失条款及其证据边界。没有迁移源码、改变安装器、构建新产物或执行远端发布。

## 设计依据与审查

- 沿当前源码确认根 JS/TS 聚合、实际 Cargo/Swift owner、Service/Tauri 循环与 notices 输入耦合。
- 对照官方 pnpm、TypeScript、Cargo、Release Please 与 ACP 分发文档；采用范围及链接见 design。
- 三个有边界的只读审查覆盖包关系、实际产物输入与 Spec 权威。后续工程复审确认 helper 定位、Swift target、验证/发布集合区别及历史 payload 语义已明确。
- Spec 复审发现 Current workspace-runtime 的 Tilt 缺失失败条款未被原交付提案修改。本轮补齐完整 MODIFIED Requirement，并与 owner 初始化 delta 对齐；保留 Current 三个场景及 owner 初始化两个场景，新增缺失准入场景。
- 两名复审者分别确认上述工程与 Spec 修订收束。审查结论是设计证据，不是实现测试。

## 首次设计实际检查

| 检查 | 命令或范围 | 结果 |
| --- | --- | --- |
| OpenSpec 全量严格校验 | `node .runtime/openspec/node_modules/@fission-ai/openspec/bin/openspec.js validate --all --strict --no-interactive` | 最终 exit 0；91 passed、0 failed。此为工作区全量，包含保留的未提交 0.1.1 提案 |
| Current Scenario coverage | `node quality/run-test-plan.ts coverage` | exit 0；此入口验证 Current，不等于新增 Proposed 场景已执行 |
| Proposed 覆盖与 Current 保留 | 检查本轮三个产品 delta 目录中的 54 个 Scenario 引用及对应 coverage；MODIFIED Requirement 保留所有 Current 场景 | 通过；owner 初始化与交付 delta 的共享 Tilt 条款一致 |
| 本轮内部链接 | 检查 20 个拥有文件的 26 个本地链接，并核对链接目标已跟踪或属于本次新增文件 | 通过；设计 commit 不依赖未提交的 0.1.1 文档 |
| 空白与 Current 范围 | `git diff --check`；核对 `openspec/specs` 无 diff | exit 0；Current 未修改 |

原始 OpenSpec 与 coverage 输出保存在本隔离工作区的 `.runtime/delivery-workspace-design-openspec.log` 与 `.runtime/delivery-workspace-design-coverage.log`，属于忽略的本地诊断材料。最终仅暂存本轮 20 个设计/Spec 文件，提交前审查 staged diff；运行时、版本、锁文件和旧候选不纳入设计 commit。

## 首次设计保留的失败与未验证范围

本次会话此前真实运行的 0.1.1 Registry 测试 exit 101：编译通过，执行 1 项失败，错误为 `tauri Preview Bundle archive is incomplete`；Host 仍要求旧 cua-transport 材料，归档已经采用 cua-sdk。后续升级/配置调用未到达。原工作区的候选、测试改动和验证日志保留，不纳入本次设计 commit。

既有 release:check exit 1 的六个未分类输入是 Codex Connector 的 ContextObservation、LICENSE、PROVENANCE、source.patch，以及 build-codex-acp、stage-web-preview-runtime 两个脚本。它们没有在本轮补映射；本轮不重跑未受文档变化影响的构建/发布测试。

这些失败不阻止审查和提交设计，但仍阻止把相关候选描述为可发布/升级成功。全部实现、干净独立构建、原生 App、真实 Agent、远端分发与 Human Accept 均未由本轮证明。本轮设计确认也不自动授权修复上述既有实现阻塞。

## 2026-10-06 实施与验证

用户后续授权按本设计实施，由主协调者统一接口和文件所有权，产品与验证任务分批委派，并在实施后启动独立 CR。生产代码、测试与工程配置迁移到实际产品/内部包；未替代本 Change 之外的产品行为权威。

### 已执行结果

| 范围 | 实际入口或证据 | 结果与边界 |
| --- | --- | --- |
| 工作区及依赖方向 | pnpm 包发现、Cargo/Swift metadata、产品资源声明 | 四个交付产品由实际 owner 声明；Service runtime 不再反向导入具体 Tauri provider；工程共享包保持私有 |
| App 严格构建 | `SDABLE_RELEASE_NOTICES=1 pnpm package:app`；`.runtime/workspace-app-package-strict-final.log` | exit 0，实际 release App 生成；前端边界、资源及 19 种存储格式检查通过。后续 CR 修复改变输入，最终包需重建 |
| App 静态素材 notices | `SDABLE_PACKAGE_TAURI_STRICT_NOTICES=1 node apps/desktop/scripts/build-app-runtime.ts` | exit 0；719 个依赖、缺失文本 0；11 个第三方静态资产与来源字节一致 |
| Tilt 资源影响 | 真实 `deriveReleaseSets` 输入 `third-party/tilt/distribution.json` | 验证集合为 App、发布集合为空、unknown 为空；只声明真实编译资源依赖 |
| Web/Tauri 产物与升级 | `.runtime/workspace-preview-web-011-upgrade-live.log`、`.runtime/workspace-preview-upgrade-materials-live-final.log` | 真实历史 0.1.0 材料到签名 0.1.1 的工作树外安装、重新读取及运行入口验证通过；旧数据不重写 |
| Preview 材料拒绝 | 邻近 Rust 材料测试及 `.runtime/workspace-preview-materials-install-focused-final.log` | 缺声明、缺协议及错误协议拒绝；旧已提交材料与历史值保持；目录不自创运行能力 |
| Tilt 固定资产与恢复 | `.runtime/workspace-managed-tilt-focused.log`、`.runtime/workspace-tilt-asset-smoke.log` | 固定资产签名/摘要校验、跨版本读取、失败保留、清理重试与错误身份验证通过；无 App 内嵌回退 |
| 真实 Tilt 双 Attempt | `.runtime/workspace-tilt-signed-web-service-live-current.log` | exit 0，1 项实际执行；独立端口/HTTP/日志、停止一个不影响另一个、占用释放后卸载 |
| 原生组件缺失与安装 | `.runtime/workspace-components-native-ipc.log` | 隔离标识的实际 App IPC 完成 Web 安装、真实 Service 资格检查与清理、缺 Tilt 返回未就绪且 Action/Change 不前进；显式安装后不自动重放 |
| 原生测试清理 | `.runtime/workspace-components-native-cleanup.log`；精确进程身份检查 | 组件均卸载且无待清理；仅本次隔离 App 进程已退出，日常 App 数据未修改 |
| 真实 Agent | `.runtime/workspace-agent-live-results.json` 及对应五份日志 | 5 项执行，4 通过、1 失败，逐项见下面限制；这些调用不构成 Human 授权/验收 |
| Claude 精确 npm 安装 | Connector owner 的实际 npm 探测、安装与重开测试 | 0.79.0 的 npm SRI、安装与重开通过；不把该结果泛化为未知客户端范围 |
| 初次七项 Catalog | `.test-results/runs/2026-10-06T11-32-52-082Z-d069ff89` | 7 项完成，3 通过、4 失败；Core 在准备阶段失败，不能记为 Core/Host 套件已执行。已归集 cwd、测试配置、Allure 路径及错误改写历史字面量，待完整重跑 |
| OpenSpec 与 coverage | `.runtime/workspace-openspec-final.log`、`.runtime/workspace-current-coverage-final.log` | 当时严格校验 91/0、Current coverage exit 0；之后新增 Connector delta，最终检查需重跑 |

### 独立 CR 与统一修复

独立只读 CR 确认六项：Connector 更新入口仍选内置目录、支持范围缺失、App 静态素材声明遗漏、Tilt 固定声明漏入影响集合、明确发行选择未被 Release Please 消费、Codex 自动版本与构建规则冲突。同一 Connector 根因还影响 steering 的 mutable catalog 授权，纳入同 owner 修复。

App 素材与 Tilt 依赖已通过上述真实输入验证。Connector 修复由 catalog/安装 owner 收敛来源、支持事实与实际启动材料；发布修复使用官方 Release Please 产品路径及预发布策略。最终复验结果应在本节补充，不能以修复意图代替结果。

### 第二轮 Catalog 与补充复验

第二轮统一入口的 Run 为 `.test-results/runs/2026-10-06T12-24-10-145Z-865da079`，七项全部结束：源码规模、严格类型、发布框架、OpenSpec 四项通过；Catalog 脚本、Core、前端构建三项失败。Core 为 714 passed、32 failed、2 skipped，停止于 Core 步骤，后续完整 Host 套件并未执行。前端实际构建通过，但 chunk 合同检查失败；Catalog 脚本为 39 passed、12 failed、1 skipped。原始结果完整保留。

本轮有界归集区分本次迁移和既有问题：prompts 的十项失败来自测试仍指向旧资源根，四处路径改到 App 资源 owner 后，实际 `context::tests` 聚焦执行 20 passed、0 failed。Preview 独立缓存失败来自清单写入在交付目录内创建持久锁，第二次清单把锁纳入材料；归档入口已持有产品专属锁，故复用已有 `writeBuildFileIfChanged` 完成原子写入。原独立缓存测试实际 1 passed、0 failed，正式归档随后重建。其他打包夹具和 chunk 定位由其 owner 统一修正；不能以聚焦结果覆盖此 Run 的失败。

其余 22 项 Core 失败经最小 HEAD 对比确认为既有：ActionExecution 夹具缺 `resultSourceTurnId` 一项；layout4/5 历史回读契约两项；layout7 历史读取器与版本断言五项；其余升级链/版本断言十四项。相应生产与测试文件未被本次迁移修改。现有 Catalog 没有独立完整 Host definition，Runner 遇 Core 失败即结束该 definition；没有修改断言、跳过步骤或建立临时入口绕过。Human 已明确选择“保留失败，本轮不修复这些问题”；本轮保留完整 Host 未执行的验收边界，不再扩展修复。

Connector 最新 owner 聚焦结果为 17 passed、0 failed、3 ignored，实际 steering 为 4 passed、1 ignored；真实 Claude npm 精确安装/支持事实原子发布/重新打开一项通过。独立 CR 已确认按 Agent HTTPS 来源、实际候选/客户端事实、安装时复核及启动时基于真实材料协商的链闭合；修复态版本不再借候选版本，未知支持格式及缺安装记录的组合仍保留当前与备份材料。

发布修复通过固定 Release Please 17.11.1 的实际离线调用矩阵：无选择零个 PR、仅 Tauri 一个、两个选择两个、Codex 修复产生 `1.12.0-sdable.2`。派生版本只允许同一真实上游版本，实际临时 `.2` npm 材料构建、上游类型检查与四项测试通过。上述只是 dry-run 和本地验证，未执行远端 PR 或发布。

### 保留的失败与未验证边界

- Codex 历史重开实际加载同一 Provider Session 并重放两条消息；继续回复含正确 token，但前置 CLI skills-context 警告导致精确回复断言失败，exit 101。保留原断言和失败，不重试或修改无关 CLI 配置。其余为 Codex Turn/工具、Codex 新建及恢复的原生权限选项、Claude Turn、Claude 历史重开通过；测试中的权限选择是隔离验收输入，不是产品 Human Accept。
- 新独立 `@sdable/codex-acp@1.12.0-sdable.1` 公共 npm 探测返回 E404。本地 npm 包安装与 ACP initialize 不证明公开可用；当前任务没有执行 npm、CDN 或 GitHub 发布。
- 原生 fixture 的显式 `set_change_runtime_selection` 路径触发既有同步 `block_on` 嵌套异步运行时 panic。与 HEAD 的相应生产调用链对比确认是既有问题；本次以正常的 Project 默认目标继承完成所需缺失/安装证明，没有修复或绕改该生产路径。空 Service、Resume/Rework/Preview 各入口及原生忙碌 UI 尚未逐项验收。
- 现有 Browser UI 在成功重试后期待全局旧 Toast 自动消失，以及 Preview Dialog/Toast 计数的断言，与 HEAD 的既有行为不一致；保留失败，不改旧断言制造通过。新增组件区域定位和调用行为单独验证。
- 工程 commit、真实本地构建、测试与 CR 都不代表 SDable 已自托管本流程；定义确认、正式发布、合并与 Human Accept 仍是外部边界。

### 最终 Preview 与 Agent 复验

两个 Preview 在清理各自 stage 后独立完成严格许可证打包，日志为 `.runtime/workspace-preview-web-package-material-final.log` 和 `.runtime/workspace-preview-tauri-package-material-final.log`，均 exit 0。工作树外解包与实际运行记录在 `.runtime/workspace-preview-material-final-verification.log`：Web/Tauri 的 schema、templates（分别 2/1）、validate、当前 notices 字节和全部声明材料通过，归档不再带打包清单的写入锁。正式签名目录准备器再次验证实际大小、摘要和签名，仅生成本地待发布索引。

| 材料 | 大小 | SHA-256 |
| --- | ---: | --- |
| Web Preview 0.1.1 darwin-aarch64 | 208413911 | `0bdb837e3cfd69e2747f68578382713e388388175855a4cc1eb51d0a3bc609d1` |
| Tauri Preview 0.1.1 darwin-aarch64 | 42887057 | `7e310c02d2ee2fe08fb500531406bd6b7fc74e0c5e428101b1020bb61fa51093` |

最终 ACP 代码复验只重跑原授权范围内两个已通过的真实 Turn，Codex 和 Claude 各 1 passed、exit 0。新映射 `.runtime/workspace-agent-final-acp-turn-results.json` 关联两个新日志；原五项 4 passed / 1 failed 的映射未改，Codex history 未重试。两次复验使用隔离临时工作目录和固定 token，不含业务仓库内容。

### 最后一次 Catalog、构建与补充审查

最后一次七项 Catalog Run 为 `.test-results/runs/2026-10-06T12-58-33-424Z-476f6b7e`，总结果仍为 failed，未重跑 Human 要求保留的 Core 失败：

| Definition | 实际结果 |
| --- | --- |
| source-size | 6 passed |
| typecheck | 10 passed，实际覆盖 13 个 TS 项目 |
| agent-brand | 11 passed |
| release-framework | 29 passed |
| openspec | 1 passed，内部 strict 校验 91 passed / 0 failed |
| catalog | 51 passed / 1 skipped，definition 状态为 skipped；冻结环境未带真实 Tilt 下载归档。原工作区同一 Tilt 归档测试实际 1 passed |
| frontend-build | 2 passed / 1 failed；构建完成，500,000 字节 chunk 门禁失败 |

前端 chunk 经相同工具链、实际 HEAD 源码的临时独立构建确认：原基线 503,820 字节，本次 510,398 字节，原有分包策略已超过 500,000。保留门禁和失败，未提高阈值或扩大本轮为前端分包重构。完整 Core/Host 的限制继续以第二轮 Run 及 Human 的保留决定为准。

最终 App 严格构建 `.runtime/workspace-app-package-delivery-final.log` exit 0，生成实际 `SDable.app`；719 个 notices 依赖缺失文本为 0，资源隔离和 19 种存储格式检查通过。再从实际 App 检查 11 个静态资产及根 notices 字节与当前来源一致，未装入 Tilt、Codex 或 Preview runtime 根。该产物检查不替代尚未执行的最终 App 全路径原生验收。

补充共享 Service 执行最初为 50 passed / 4 failed，记录在 `.runtime/workspace-service-shared-final.log`。沿生产者归集为三组：Tauri staging 只生成 JavaScript 而遗漏官方 SDK（两个子进程 stderr 均为 `ERR_MODULE_NOT_FOUND`）；一项测试漏掉真实 Host 始终传入的 `bundleId`；历史 fixture 的物理定位仍指旧目录。修复在既有 Tauri composition 统一 SDK 装配，正式 builder 删除重复调用；测试请求补齐真实身份，历史定位复用已有 resolver，冻结身份与原断言保持。修复后 `.runtime/workspace-service-shared-repaired.log` 为 56 passed / 0 failed；其他直接调用方 `.runtime/workspace-tauri-staging-callers-final.log` 为 32 passed / 0 failed，覆盖真实 SDK 拒绝、daemon 断开后重连及测试 Provider 的失败恢复；tests 类型检查 exit 0。没有把这些聚焦执行记成完整 Host 套件。

独立 CR 还发现 Tauri notices 将工程资源引用直接用作制品复制路径。已在 Tauri owner 仅声明实际 CUA supplemental assets，根 LICENSE/TRADEMARK/notices 继续由统一收集器复制。最后正式打包 `.runtime/workspace-preview-tauri-package-composition-final.log` exit 0，产物摘要与上表完全一致；最终目录准备器重新验证两份归档的大小、摘要与签名，记录在 `.runtime/workspace-preview-composition-final-verification.log`，仅生成本地索引。早期拼错命令名的一次调用未启动构建，随后使用现有 `package:preview:tauri` 入口完成，不计作产物证据。

新增 UI 来源/隔离用例 4/4、First Setup Guide 的缺失组件与显式候选用例 1/1 通过，Guide 可读取来源并确认候选；旧 Toast/Dialog 失败仍保留。打包迁移测试 35/35、实际产品资源影响用例 13/13 通过；真实 HEAD release impact 无 unknown owner。以上补充执行后的独立只读 CR 确认当前无未关闭的 P0/P1/P2。审查和提交都不是 Ready、Human Accept 或远端发布证据。
