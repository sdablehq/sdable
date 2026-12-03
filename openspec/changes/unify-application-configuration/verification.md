# 验证记录：统一应用配置

本次 init 整合的独立结果见 [合并记录](init-integration.md)。下文是原分支各自的历史证据，不自动证明整合候选。


## 2026-10-07 后续授权实施：Connector 切片

下方“本轮仅文档/运行实现不变”属于之前Spec阶段。后续授权已通过统一配置owner装配 defaults→environment→test.local、不可变内容路径、根及产品dev/build继承、显式Host build输入；本轮仅真实消费connectors分组，没有完成Tilt/Preview/updater整体迁移。Connector实际Host、UI、构建及真实首Turn分层证据，保留Core/chunk/Toast失败和Registry缺失请求边界见 [Connector实施验证](../bind-codex-connector-to-sdable-release/verification.md)。配置邻近Node测试经现有release-framework Catalog执行；Host embedded_contract精确测试1/1通过。整体配置Change、Current推广、Human Accept和发布仍未完成。

## 2026-10-07 连接器目录协同

本轮按已确认方案修改连接器来源差量、配置字段和迁移计划；同步只读详情与过期检查的边界，并把 npm 目录包纳入显式本机准备。配置架构、Current 与运行实现不变。

四个相关 Change 的 strict 均 exit 0、valid=true；本 Change 38/38 个 Scenario 与 coverage 一一对应，三个 MODIFIED Requirement 保留 Current 全部 7 个场景。只替换两个旧来源场景；本轮 17 份文档本地链接存在，末尾空行修正后 whitespace 通过。Current 内容摘要与 Catalog revision 写入前后相同：1559 个场景全部 unchanged，41 个 Definition、2 个 Test Set、1526 个有绑定、1523 个可执行、36 项既有待维护。

完整命令、双 Change 覆盖结果、基线及未执行范围见 [本轮 Connector 验证记录](../bind-codex-connector-to-sdable-release/verification.md)。未运行新功能、原生、真实 Agent 或公开发布验证，不推断实现完成。

下方为本次协同之前的真实文档检查；其中旧来源规则及“领域 delta 与第一版相同”的结论只适用于当时版本。

本记录分开保留本轮实现检查、Catalog Run、基线对比和先前 Spec 文档检查。只有各层实际执行结果支持相应结论；不代表 Human Accept、Current 推广或发布。


## 独立 CR 六项修复验证（2026-10-08）

本批基于首次实现提交 `dc4d06c438984d2ff4dcca47ccfe61aa90edf671`，仅修复首轮独立 CR 的六项缺陷。原因归组、成熟方案和责任边界见 [CR 修复记录](cr-rework.md)。本批仍保持 38 条 Proposed Scenario，不推广 Current，不改变已记录的原生、真实 Agent 与生产交付缺口。

### 冻结 Catalog 与保留的失败

同样从 `quality/runner/execution.ts` 的 `startRun` 进入统一 Catalog，2 workers、mechanical、report=false、timeoutMs=1800000。首轮选择 source-size、typecheck、catalog、application-configuration；修正两处本次类型错误后，仅重跑受影响的 typecheck 与 application-configuration。

| Run | 结果与材料摘要 |
| --- | --- |
| `2026-10-08T08-02-39-563Z-88f310aa` | outcome=failed。source-size 6 通过；catalog 55 通过、1 因缺真实 Tilt Catalog 跳过；application-configuration 41 通过；typecheck 在 npm fixture 的空数组断言缩窄与 material 可选参数类型处失败。材料摘要 `afed2496e2f9ca543867e472e2506ec762ec5bd6207d5acf645bffce8545262f`。 |
| `2026-10-08T08-07-48-505Z-f4e4badb` | outcome=passed。typecheck 10 项通过（1 个完整类型检查进程、9 个工程用例）；application-configuration 41 项通过（23 Node、18 浏览器）。材料摘要 `2b9c5624b27e1019e974c100b0f82b06516fe42fab34969e876e59822ef98f5a`。 |

前轮失败及 catalog skipped 状态未改写。两处修正只调整类型声明与断言表达，之后没有产品源码变更。既有旧 Settings 进度断言失败仍见 CR 修复记录；完整 Core/Host、原有 UI 和 chunk 门禁的基线问题未重新调查或修复。

### npm、准备与 UI 的实际消费者

- 共享 bundle 在 Node 24.15.0/npm 11.12.1 和 Node 22.16.0/npm 10.9.2 下分别 2/2 通过；旧版解析器适配、full/corgi 表示分歧、未选中的旧 Git 版本、缺失 optional peer、别名、必需依赖缺失、错误摘要和显式重试均经过实际操作。直接 URL、Git/hosted Git、file/directory、重定向被拒绝，受控外部目标请求数为 0。主候选仍要求精确 SHA-512；依赖按声明 SRI 校验字节。
- 真实无 uplink Verdaccio 回归 1/1 通过。记录位于 `.runtime/application-configuration/cr-npm-20261008/` 的 `npm-current-bundle-tests.log`、`npm-old-bundle-tests.log` 与 `npm-verdaccio.log`。Node 20.19 和 22.0 未实际执行，不能从上述版本外推全部兼容。
- 构建与准备定向命令 19/19 通过：`node --test quality/runner/application-build.test.ts quality/cases/scripts/stage-tilt.test.ts quality/cases/scripts/release-packaging.test.ts tooling/build/src/prepare-local-delivery.test.ts`。Tilt 使用真实签名 fixture 打包后，默认准备入口在不传覆盖参数时消费同一配置位置；新 SRI 用例证明旧 SHA-1 lock 与 SHA-512 pack 对应同一字节时通过，错误字节拒绝，恢复后成功。最终共享消费者均再由上述 Catalog 执行。
- 新来源 UI 用例与既有 packaged 向导用例共 6/6 通过，覆盖 test Settings/向导/维护、production 空输入由 Host 选择、显式草稿按 Agent 隔离、读取失败与重试。它们证明浏览器到命令参数的接线，不能替代真实 Agent 连接。

### 独立冻结 Host 编译与失败恢复

以只含 Cargo 步骤的 `storage-upgrade-native` Definition 选择准备材料，记录选择命令但不执行其 live 用例。共同 bundle owner 生成并冻结 `apps/desktop/.runtime/sdable-npm-registry.mjs`，没有预先依赖完整 runtime 构建。实际冻结目录为 `.test-results/application-configuration-independent-host-2026-10-08T08-03-11-277Z/material/source`：

- source digest：`ce688efd04766e1d645c5f1215a98ee6fba064175fb08a2c3da7cde07f8e1e54`；material digest：`45f62a9b1507c5545f9403e8d719e2209a786a4f3ae86133498d13d0626cfec1`。
- sidecar SHA-256：`2dcc347f01d4ce44e275b362c4157816afb3dcf33fa442ffe851f452bf7f4a00`，与冻结 artifact 记录一致。
- 在独立 CoW fixture 中删除该 sidecar 后，设置同一冻结 Host 配置，Cargo exit 101，精确停于 npm.rs 的 include_str 缺文件。第一次未传 Host 配置的命令只验证到 build.rs 缺输入，未作为 sidecar 缺失证明；补齐该输入后才得到上述精确失败。
- 从冻结源码调用同一 `buildNpmRegistryBundle` 恢复后，bundle 摘要完全一致。实际执行 `cargo test --manifest-path <fixture>/apps/desktop/host/Cargo.toml --lib --no-default-features agent_connectors::`，19 passed、0 failed、3 ignored、902 filtered，exit 0。3 项 live 用例未运行。

证据位于 `.runtime/application-configuration/cr-fixes/independent-host-material.json`、`independent-host-sidecar-missing.log` 和 `independent-host-sidecar-restored.log`。这是独立冻结材料的实际编译和 owner 回归，不是 storage-upgrade-native live Run，也不证明原生 App 已启动。

提交前，本 Change 与两个相关 active Change 的 OpenSpec strict 均 valid=true、issues=[]；38/38 个 Scenario 恰有一行 coverage，三个 MODIFIED Requirement 的 7 个 Current Scenario 全部保留，13 份内部文档的 56 个本地链接通过。新的独立 CR 在修复 commit 后运行，其进程日志与最终报告单列于忽略的 `.runtime/application-configuration/`，不将审查中发现的新问题自动扩入本批修复。

### 第 6 项恢复回归的实际复现与修复

第二轮独立 CR（PID 21078，2026-10-08T08:20:48Z–08:35:28Z，exit 0）对 `88bf035e62c42ba0389dd4f4414215a49ec85458` 确认前五项修复，第六项首次路径已连通，但发现重复准备时归档名继续增长的 P2 回归。报告保留在 `.runtime/application-configuration/independent-cr-20261008T082048Z/review.txt`；未覆写为通过。

该回归属于第 6 项相同准备/恢复边界。扩展既有实际无 uplink Verdaccio 用例，先用真实签名 fixture 执行 Tilt 打包，再连续三次无覆盖准备：修复前实际 exit 1，第三次在 publication 阶段以 `ENAMETOOLONG` 失败，原始 cause 和长路径见 `.runtime/application-configuration/cr-fixes/tilt-repeat-before.log`。这次实际执行与 CR 的内存诊断分开记录。

准备 owner 已改为直接按经签名、大小和字节校验的 sha256 生成归档目标，复用 Tilt 既有摘要命名约定；来源文件名只用于读取，不再参与生成目标身份。同摘要目标稳定，不同摘要仍保留不同文件；原有原子发布与签名语义保持。

统一 Catalog 重跑 `typecheck,application-configuration`：Run `2026-10-08T08-41-45-707Z-5c63d009`，outcome=passed，typecheck 10 项、application-configuration 41 项通过，artifact digest `556e128d55b6325377232464e152115a764fd07f1d8c88742ff98d8724f9386c`。同一实际准备测试证明连续三次成功、Tilt 目录字节与归档目标稳定、服务停止失败时旧目录保留、服务重启后显式重试恢复。其余未触及 Host 与真实原生/Agent 边界不重复执行或扩张结论。

补充修复将在独立 commit 后再次只读复核；该后续审查的完成状态以对应进程报告为准。

## 实现与工程验证（2026-10-07）

实施位于独立 `codex/application-configuration` worktree，基于 `ed69337369a57eea125a48bed2ac4e47e7f8dc8a`；没有将主工作区既有修改纳入本轮。分工为配置生产/本机准备、Host 消费者、构建/交付入口，由主 Agent 统一接口、前端、Catalog 与验收记录。具体 38 条 Scenario 见 [coverage](coverage.md)。所有运行材料与临时测试产物均留在忽略目录，未混入正式产品。

### 统一 Catalog

通过 `quality/runner/execution.ts` 的 `startRun` 执行既有 Definition；首轮选择 `source-size,typecheck,catalog,application-configuration,core,frontend-build`、2 workers、mechanical capabilities、关闭报告生成。第二轮在修正本次 fixture 类型错误后选择 `typecheck,application-configuration,frontend-build`，参数与 Catalog 步骤保持。

| 运行记录 | 实际结果 |
| --- | --- |
| `.test-results/runs/2026-10-07T08-51-48-154Z-01160187` | outcome=failed。source-size 6 通过；catalog 54 通过、1 跳过；application-configuration 33 通过；Core 725 通过、22 失败、2 ignored。typecheck 有两处本次测试 fixture 类型错误；frontend 在该轮 timed-out，日志亦有同两处类型错误。 |
| `.test-results/runs/2026-10-07T11-06-05-265Z-fe4b47ab` | outcome=failed。typecheck 通过（10 项）；application-configuration 33 通过；frontend 构建和质量边界检查通过，chunk 门禁失败：desktop 510.69 kB，大于 500 kB。 |
| `.test-results/runs/2026-10-07T12-28-35-052Z-f6ba355a` | 最终请求边界修复后重新冻结执行：source-size 6 通过；typecheck 10 通过；application-configuration 34 通过；catalog 54 通过、1 因同一真实签名 Tilt 材料缺失而跳过。outcome=failed，未改写完整 Run 结论。 |

最终 Run 的材料摘要为 `713f43cce9d06c3fab504073d78f32f32bd0a86242ea89a622e9c84d32c6047f`；配置专项为 22 个 Node 与 12 个浏览器测试。它包含正式共享 Registry owner 的重定向、来源闭包、离线安装与失败恢复回归。与先前失败的完整 Core/Host、chunk 检查分开记录，没有重复运行或隐去已确认的基线失败。最终源码冻结后只追加本条验证记录并修正文档中的时限表述，未再修改行为源码。

前两轮的 33 项配置专项包含 21 个 Node 测试（生产器、上下文、本机准备、冻结材料）和 12 个浏览器测试（只读配置、Updater、精确候选交互）。本机准备实际启动临时无 uplink 的 Verdaccio 6.10.5，执行 metadata、lock 与 `npm ci`，记录缺包/停服务/修正后重试；这是受控 fixture 的真实 Registry 执行，不是官方 Connector 或真实 Agent 证据。Catalog 的 1 个 skip 因缺少 `third-party/tilt/.runtime/dist/catalog-v1.json` 真实签名 Tilt 材料，不能记为通过。

两处 fixture 类型错误分别为 `package-tauri.test.ts` 的 Buffer/UTF-8 JSON 读取，以及 `release-packaging.test.ts` 的 fixture 字面量类型。只修正测试构造，保留断言；类型检查与涉及两文件 11 个 Node 测试复验通过。归档缓存测试曾发现 gzip 时间戳导致相同材料摘要变化，修复实际 tar 生成的时间戳，保留原摘要相等断言；未弱化检查。Preview 跨环境消费者测试首轮因先读坏 Catalog 清除了候选，较早门禁阻断所测操作而失败；调整为先取得合法候选再修改材料 URL，保留环境拒绝、旧安装与重试断言，重跑通过。

### 浏览器与基线失败

实际运行配置、更新、Notice、连接层和 Settings 五组浏览器用例共 68 项：52 通过、16 失败，无 skipped/flaky。原始报告为 `.test-results/playwright/results.json`，开始时间 `2026-10-07T08:09:37.809Z`。12 项配置/Updater/Notice 后经统一 Catalog 再验通过；其余失败未改断言或跳过。

用 `git archive ed69337369...` 生成精确原始基线，并只复验所发现的失败，记录于 `.runtime/application-configuration/browser-baseline-ed69337369-20261007/`：

| 问题范围 | 精确基线对比结果与影响 |
| --- | --- |
| Core 22 例 | 离线构建基线 lib 后，每次 `--exact` 只执行一例。22/22 同名失败，panic 文件/行/列与完整错误文本一致（不比较线程 ID）。涉及历史 resultSourceTurnId、layout/维护及迁移预期。只证明既有失败，不声称已查明它们全部根因。 |
| 浏览器 16 例 | 16/16 同名失败，断言位置和错误片段一致；涉及连接阶段选择器、错误通知和 dialog 关闭。属于本轮之前的失败，本轮未修复。 |
| frontend chunk | 基线 `build-frontend.ts` 构建成功，但 `check-bundle-chunks.ts` 同样失败：desktop-J_QCUD4l.js 510.40 kB；本轮 desktop-DpGv2bod.js 510.69 kB。没有提高 500 kB 限制，不能将全部差值单独归因于一个组件。 |

比较文件分别为该基线目录下 `comparison.json`、`.runtime/core-baseline-evidence-20261007/comparison.json`、`.runtime/frontend-baseline-evidence-20261007.json`；完整命令、退出码与原始日志保留。这些失败使全套不能标为通过，但没有扩大授权去修复其无关根因。

### Host 与错误消费者补验

Core 前序失败使正式 Run 未执行后续 Host 测试，因此复用同一个 Catalog core Definition 的原 steps 0/2/5，以及相关结构化错误消费者 step 4，通过现有 `freezeMaterial`、`executeStep` 独立补验。证据目录 `.test-results/application-configuration-host-2026-10-07T11-12-42-982Z`，原 Definition 字段、资源与命令不变。这不是一个通过的完整 core Run。本次冻结材料 digest 为 `e8ca8eb087ef02d636a0b42a5d3823d26de0568d6631f3b68cf706d0e7edeb18`。

| 原步骤 | 实际执行结果 |
| --- | --- |
| 0：prepare runtime | exit 0，通过。 |
| 2：Host 全套 | 849 通过、11 失败、61 expectedIgnored，exit 100；全部 860 个非忽略用例实际执行。 |
| 5：Host build | exit 0，通过。 |
| 4：错误与前端边界 Node | 53 通过、1 失败，exit 1；唯一失败为 `all product error notices use the shared ErrorProjection`，`error-projection.test.ts:172` 扫描旧 `src` 路径得到 ENOENT。 |

同一冻结 Host 中受影响 owner 子集为 application_configuration 4、agent_connectors 23、app_update 5、managed_tilt 7、preview_bundle 37、preview_provider 5，合计 81 通过；对应 7 个 live 用例明确 ignored。它们与首轮 Core 失败、其余 Host 失败分开，不把局部通过当作完整 core 通过。

Host 失败的精确名称和诊断保存在补验 `supplement.json` 与 JUnit。精确旧基线仅定向执行这 11 项：4 项重现原断言失败（change_execution 管理路径、change_history 缺 resultSourceTurnId、service_bundle 异步调用断言、storage_maintenance 错误 sources 数量）；7 项两边均缺服务材料或旧 entry 路径，作为材料不可用单独记录，不声称产品根因已确定。Node 唯一失败也在基线精确复现。证据为 `.runtime/application-configuration/host-baseline-ed69337369-20261007/host-baseline-evidence-20261007.json`。

基线初次 APFS 克隆的 Cargo target 复用了本轮 build-script 二进制，错误要求旧源码中不存在的新配置输入。核对旧 build.rs blob 与所有 manifest 路径后，仅对该独立 target 的 sdable-desktop 包执行 clean 并重新编译，成功后才运行 11 项。此前两次编译失败不作为产品基线结果；没有向旧基线注入新配置或修改源码。

### 实际请求边界的复现与收口

上述首轮冻结 Run 后，来源复核发现三类同根因缺口：组件 curl 跟随 HTTPS 重定向至回环，Updater 默认客户端跟随至环境外目标，以及 npm 在解析和获取归档时跟随到 Registry 之外。复现全部使用回环 HTTP/TLS 记录器，生产域名仅由测试客户端映射到本机；没有发起外部探测。原型与请求证据位于 .runtime/application-configuration/redirect-probe-20261007/ 的 updater-results.json、two-stage-compatible-results.json、two-stage-compatible-vary-results.json。

相同记录器证明：逐跳环境策略在目标请求前拒绝跨环境地址，合法重定向成功；make-fetch-happen 14.0.3 的标准 npm 缓存可供当前 npm 11.12.1 离线使用，Vary: Accept 的完整/精简元数据均可读取，alias/range 解析后只获取选定归档。元数据/归档重定向的目标为零请求；删去必需缓存后 npm ci 明确失败且零请求；服务停止时已有缓存也不能替代本次在线来源验证。这些是修复设计的实际原型证据，正式代码回归单独记录，不能用原型替代最终实现检查。

正式 HTTP 测试进一步确认当前 tauri-plugin-updater 2.11.0 在 Updater::check 构造 Update 时将 download timeout 置为 None；仅设置 builder timeout 不会限制下载响应体。修复在插件已有的共用客户端配置接口施加同一注入总时限，同时约束检查与下载，不修改第三方 SDK 或放宽签名验证。

### 最终 owner 验证与依赖材料

正式 Node owner 的源码定向测试 7/7 通过，正常 runtime 构建后的实际 bundle 回归 1/1 通过；Desktop、tooling/build 与 quality 三项 TypeScript 配置检查通过。真实执行为 Node 24.15.0/npm 11.12.1，旧 SHA-1 依赖仍可安装，错误 SRI 被拒绝；Node 20.19/22.0 只核对了依赖声明范围，未冒称运行过对应二进制。完整/精简 packument、别名范围、仅选中归档、来源拒绝、停服务及显式重试均包含在正式回归。证据为 .runtime/application-configuration/registry-final-verification.json 与 registry-final-bundle-smoke.log。

最终 Host 对全部受影响 owner 实际执行 84 项，84 通过，exit 0，28.698s：Connector 19、配置 4、HTTP 2、Updater 6、组件下载 4、Tilt 7、Preview Bundle 37、Preview Provider 5。另有 840 项因 filter 或既有 ignored 未执行，不能称为 840 个 ignored，更不能把该结果称为完整 Host 通过。非测试 Host build exit 0，55.48s。证据为 .test-results/application-configuration-host-owner-final.json；Host 源码摘要 9493d102191a4fa95f1311f2009d251044afdb48563271a21c9857e1825cb40e，嵌入 npm bundle 摘要 9609351f43f7098dbf09c6d6f07d9c96ef131ea9aaa1ad2c9e88e90ee6a5175b。

旧 online npm 与 fake curl 测试改为真实 Registry/HTTP fixture：精确候选重检、忙时拒绝、归档 manifest 失败、历史来源、原子安装中断和显式重试仍有断言。删除的 pinned-install/错误归档/清理重试用例归入 exact_candidate_recheck_and_busy_publish_keep_prior_material 与 selected_archive_manifest_failure_keeps_prior_material_and_explicit_retry_recovers；旧 Node shebang 假 argv 断言由选定 Node/npm 的实际执行替代；旧三个 preflight/lock/source 测试由共享 TS owner 与 N1/N2 的实际请求测试替代。没有为减少失败跳过行为检查。中间 47/2 的两处 fixture 失败分别为绕过 Catalog parse owner 及仅比较 ErrorInput 表面字符串；调整真实生产入口与原生错误 cause 断言后保留零目标请求和历史字节检查，最终通过。

新增依赖曾产生 4 项许可证正文缺口。现在沿既有 supplemental 机制登记：imurmurhash 0.1.4 使用 release commit README 原字节；其余三项以精确版本 manifest 的许可声明关联固定 SPDX v3.27.0 标准文本，basis 明确上游未提供软件专属版权正文，未从 author 或其他版本推造版权行。Desktop 实际依赖闭包以 strict:true 执行现有 notice staging：784 packages、missingTexts=0、unknownLicenses=[]、runtimeGaps=[]、strictFailed=false。原生签名和发布资格并未由此得到证明。

### Spec、工程边界与未执行项

- 本 Change 及 `bind-codex-connector-to-sdable-release`、`deliver-managed-components` strict 校验重新执行，均 valid=true、issues=[]。38/38 delta 三元组在 coverage 恰有一行；三项 MODIFIED 保留原 Scenario。Current 未修改。
- Catalog 当前 42 Definitions、2 Test Sets；Current 1559 场景及既有 36 项待维护保留。Proposed 对照表没有伪造 Current 产品绑定。
- 旧 `SDABLE_TILT_CATALOG_URL`、`SDABLE_PREVIEW_BUNDLE_CATALOG_URL` 的有效读取与个人 Catalog 默认文件已退出。残留测试 URL、独立 Agent 操作时限、退出清理时限和历史文档不属于重复交付默认值；未据同一数字扩张修复。
- 发布框架 `check` 通过；`impact ed69337369...` 给出验证范围 app、codex-connector、preview-tauri、preview-web，selected release set 为 none。首次只读沙箱阻止 Swift 临时缓存写入，允许正常工具缓存后复验成功；未新增发布意图。
- 已加入手动 production CI 接线，并按 [Tauri CLI 公开环境变量](https://github.com/tauri-apps/tauri-docs/blob/v2/src/content/docs/reference/environment-variables.mdx) 与 [macOS 签名说明](https://v2.tauri.app/distribute/sign/macos/) 核对证书输入。没有运行真实 CI、Apple 签名、公证或远端发布。
- production 输入仍缺已确认的来源；本地 preflight 正确拒绝缺项。App 更新默认明确禁用，启用的配置 fixture 通过不能代替真实签名更新。
- 尚未执行 Finder 启动/冲突旧变量/原配置不可达、真实官方组件安装与重开、真实 Agent 连接/工具/权限/Turn/重连、真实 App 更新或公开材料回读。具体输入和未完成任务在 tasks 中保留。

## 本次架构修订（2026-10-07）

范围：将长期配置契约与 SDable 策略分层，补充成熟方案比较及独立迁移清单，将本机准备移交 release-verification。运行实现及 Current 不变。

本轮重新执行下列三项 strict 命令（完整命令见后面的第一版记录）：`unify-application-configuration`、`bind-codex-connector-to-sdable-release`、`deliver-managed-components`。三项均 exit 0、valid=true、issues=[]。

一次性只读 Node 检查得到：

| 检查 | 本次实际结果 |
| --- | --- |
| capability / Requirement / Scenario | 6 / 15 / 38 |
| delta 与 coverage 三元组 | 38/38 恰有一行，无遗漏或多余行 |
| 对第一版提交的场景映射 | 原 35 个全部保留，新增 3 个 |
| 完整 MODIFIED Requirement | 3 个，保留 Current 的全部 7 个原 Scenario |
| 本机准备的责任移动 | Requirement 正文逐字相同，仅从配置移到交付验收 |
| 未改的领域 delta | agent-connection、managed-component-delivery、app-update、application-settings 与第一版内容相同 |
| 内部 Markdown 链接 | 检查本 Change 及关联文档共 18 份，31 个本地链接均有效 |
| whitespace | `git diff --check` 通过 |

通过现有 `loadCatalog`、`validateCatalog`、`inspectCurrentScenarios` 和 `projectScenarios` 重读仓库 coverage，写入前后相同：Current 1559 且全部 unchanged，Definition/Test Set 41/2，有测试绑定/可执行 1526/1523，needsMaintenance 36。六个 capability 的既有分布见第一版记录，未新增产品测试绑定或修改 Catalog。

coverage 汇总首次因一次性只读脚本误用 `catalog.sets` 字段退出；按实际 `testSets` 与 `summary` 结构修正后重跑成功。这是本次检查脚本错误，不是产品测试失败，未修改仓库实现来消除它。

本轮只改 OpenSpec 文档。新增三个场景是待实施的配置确定性、消费者启用前拒绝和输入适配隔离验收；未执行运行实现、原生、真实 Agent 或发布验证。原有 36 项待维护保持原样。提交前按这八份文档审查 staged diff，其他工作的文件不纳入本次提交。

## 第一版记录（提交 6ca6b5a0ab12c92db8b1431417c7356ea2734c6a）

日期：2026-10-07。范围：新增统一应用配置 Change，并协调两项已有 active Change 的来源规则。本记录是外部文档检查结果，不是 SDable Test Run、原生运行证据或 Human Accept。

### 实际执行

使用仓库现有 OpenSpec runtime，逐项执行：

```sh
node apps/desktop/.runtime/openspec/node_modules/@fission-ai/openspec/bin/openspec.js validate unify-application-configuration --strict --no-interactive --json
node apps/desktop/.runtime/openspec/node_modules/@fission-ai/openspec/bin/openspec.js validate bind-codex-connector-to-sdable-release --strict --no-interactive --json
node apps/desktop/.runtime/openspec/node_modules/@fission-ai/openspec/bin/openspec.js validate deliver-managed-components --strict --no-interactive --json
```

三项均 exit 0、valid=true、issues=[]。新 Change 有 6 个 capability delta、12 个 Requirement、35 个 Scenario。

一次性只读 Node 检查解析六份 delta 与 [coverage](coverage.md) 的 Capability/Requirement/Scenario 三元组：35/35 恰有一行映射，无遗漏或多余行；三个 MODIFIED Requirement 与对应 Current 比较，原有七个 Scenario 名称全部保留。关联 active Connector 的 Scenario 名称保留，其两个来源 Scenario 的语义修订明确标为待实施。内部 Markdown 文件链接检查通过。提交前另检查 staged diff 和 whitespace。

### 仓库现有 coverage 基线

通过现有 `loadCatalog`、`validateCatalog`、`inspectCurrentScenarios` 与 `projectScenarios` 只读检查当前仓库，而非修改 Catalog 或执行测试。写入 Spec 前后统计一致：

| 项目 | 结果 |
| --- | --- |
| Current Scenario | 1559，全部 unchanged |
| Test Definition / Test Set | 41 / 2 |
| 有测试绑定 / 可执行 | 1526 / 1523 |
| needsMaintenance | 36 |

36 项待维护分布：application-settings 5、application-visual-system 16、behavior-catalog 7、principle-management 4、project-management 1、workspace-runtime 3。它们是当前工作区已经存在的覆盖状态，本轮不修复或掩盖；计数不是失败测试数量。`quality/catalog/definitions.json` 含其他工作的既有修改，未纳入本次提交。新增 Proposed Scenario 暂不写入 Current coverage 作为“已实现”绑定。

### 证据限制

- 本轮未修改运行实现、配置文件、构建脚本或 CI；未运行配置功能、完整 Core/Host、前端构建、原生 App 或真实 Agent 测试。
- test/production 解析、ConfigService 注入、来源替换与本机准备仍为 Proposed；上述 strict 与文档检查不证明这些功能可运行。
- 生产地址、公钥/发布权限、公开制品、索引、真实 HTTPS 下载和发布后回读尚未验证。来源已有硬编码不等于它当前真实可用。
- Current 未推广，原有运行行为仍在；配置体系的实施与后续各层证据见 [tasks](tasks.md)。
