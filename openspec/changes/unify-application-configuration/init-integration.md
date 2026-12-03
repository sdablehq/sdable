# init 合并范围与验证

本次整合以 init 的统一 npm Connector 目录及 Host 同步/异步边界为依据，接入配置分支的完整配置生产、网络约束、本机交付与已审查修复。Current 推广、Human Accept、发布和真实 Agent 验收不属于 Git 合并。

## 冲突归组

| 归组 | 原因与证据 | 收敛边界 | 必要验证 |
| --- | --- | --- | --- |
| 配置契约 | init 的 Connector 配置最小生产器与完整配置生产器同时存在；字段已从默认 Support URL 改为共享 npm 目录 | 复用完整配置解析、构建上下文和 Host 快照，接入 catalogPackage/catalogTag/checkIntervalSeconds；删除临时入口 | 配置正反例、上下文继承、冻结材料及类型检查 |
| Connector | 配置分支仍有来源编辑和旧候选；init 已删除这些入口并由 Host 持有运行期检查 | 保留统一目录、候选确认、每 Agent 状态和恢复 owner，接入已审查 Registry 操作；本机准备发布同协议数据包 | 目录与安装、同源依赖、拒绝与恢复、Settings/引导/提示及旧入口零残留 |
| Host 执行 | init 已将下载、安装和组件就绪检查改为 awaited owner；配置分支增加交付输入与 HTTP 策略 | 保留 awaited 边界并传递不可变配置，阻塞回调只在既有 owner worker 中执行 | Host 定向测试、执行边界门禁、组件失败/重试 |

自动合并的文件同样按调用链检查。以下结果来自本次整合材料；此前分支报告只证明各自原提交，不自动证明本次合并候选。

## 2026-10-08 实际验证与合并边界

首轮整合输入：init `77e22b08587291fc5375d129c320cf7592225636`，配置分支 `6fe200a23c2b3747b0627e106b0d8c1572df2db8`。整合在独立 worktree 完成，原主工作区和源分支的跟踪文件保持不动；整合提交 80f7b48e4977ece9b666896651e70d9eb02d30fb 保留这两个输入作为双亲；后续并发更新的整合结果见末节。

### 通过的必要验证

- 四个 active Change（本 Change、bind-codex-connector-to-sdable-release、deliver-managed-components、enforce-host-execution-boundaries）OpenSpec strict 均 valid=true、issues=[]。
- 六个 capability、15 个 Requirement、38 个 Scenario 与 coverage 恰好一一对应；三个 MODIFIED Requirement 保留 Current 的全部 7 个 Scenario，62 个本地文档链接可解析。Current 未修改。
- Run `2026-10-08T09-46-25-450Z-434f3863`：source-size 6、typecheck 10、release-framework 41、OpenSpec 运行包 1、frontend-build 3 通过，包含未放宽的分包门禁；Catalog 55 通过、1 因缺真实 Tilt 材料跳过，不能标为全通过。
- Run `2026-10-08T10-02-16-673Z-f2c99547`：application-configuration 40/40 通过（23 Node、17 浏览器）。材料摘要 `06d9aaabb28c1f504172cb0d83db9920495728aee50585273312973b94511ad9`。
- Run `2026-10-08T10-04-36-703Z-a9785837`：Host 执行边界的两个步骤通过，包括全部 7 个编译器正反例。材料摘要 `bed894b196d0371fa03218ee1c0494eaa020bb09e0f2359bf8892f84cab219aa`。

### 完整 Core/Host 结果与已知失败

首轮 core Definition 的 Rust 步骤实际执行 746 项：724 通过、22 失败，另 2 项 ignored；加上前置准备步骤，Catalog 计数为 725 通过。22 项失败的名称与已捕获的诊断位置/消息，在归一化线程 ID 后和 `2026-10-07T08-51-48-154Z-01160187` 完全一致。对照保存在 `.runtime/init-integration/core-failure-comparison.json`。未继续调查或修复其无关根因。

Core 前序失败阻止 Host 步骤，因此通过现有 `freezeMaterial`、`executeStep` 补验原 core Definition 的步骤 0、2、4、5，未改变命令或新增全套入口。材料为 `.test-results/init-integration-host-2026-10-08T09-58-47-028Z`，摘要 `c23588feef029e0a569129e37438400d8bf5c1833d1f2f8d2077bb926b8d8207`：

| 原步骤 | 实际结果 |
| --- | --- |
| 0 运行材料准备 | 通过 |
| 2 Host 全套 | 878 通过、4 失败、62 expectedIgnored；全部 882 个非忽略用例实际执行 |
| 4 错误与前端边界 Node | 53 通过、1 失败 |
| 5 Host 构建 | 通过 |

4 项 Host 失败仍属于先前 [验证记录](verification.md) 的同名问题：context_mcp 的旧 Service Bundle entry 路径不可用；change_execution 的 ManagedPathOutsideRoot；change_history 缺 resultSourceTurnId；storage_maintenance 的诊断 sources 数量断言。Node 唯一失败仍是 `all product error notices use the shared ErrorProjection` 扫描旧 `src` 路径得到 ENOENT。旧 11 项 Host 失败中的其他项在本次整合材料已通过，不能据此归功于本次配置改动。

受影响 Host owner 子集全部通过：application_configuration 4、application_http 2、agent_connectors 27、app_update 6、startup_execution 2、managed_component_delivery 4、managed_tilt 9、preview_bundle 38、preview_provider 5，共 97 项；对应 6 个 live 用例保持 ignored。完整 Core/Host 仍非全绿，这些局部通过不能替代全套结果。

### 过程中保留的失败与恢复

- 新 worktree 首次缺少正常运行材料，prepare:runtime 完成后再编译；接口适配中补齐异步 Node 解析及新 startup fixture 的配置构造。
- 首轮 Connector 为 26 通过、1 失败、2 ignored：旧历史 fixture 使用虚构 SRI，与新真实归档不符。保留旧 schema-1 字面格式，仅使用真实已安装归档 SRI 构造该历史输入；全部原断言保留，随后 27 通过、2 ignored。取消等待时 scratch 生命周期、发布失败、精确复核和重试继续通过。
- 首轮浏览器 14 项未启动，因为新 worktree 默认浏览器目录缺失；指定已安装缓存后，通过上述完整 40 项专项。
- 首轮 Host 边界检查指出 3 个 HTTP 测试的同步根入口缺少说明；按 init 已有的测试入口约定逐函数标注，未修改生产路径或门禁规则，随后门禁通过。
- 一次重跑尝试误用了执行器已自动清理的 Run Cargo cache，尚未开始测试即退出；保留该 Run 和日志，随后使用仍存在的独立缓存完成验证。它不算产品测试结果。

### 工程收束

暂存差量已审查，冲突标记清零；旧配置变量、旧构建临时入口、Connector 来源表单和 defaultSupportSources 的有效运行入口清零。旧支持记录、来源快照及历史证据仍原样保留。必要检查通过后以 merge commit 收束，并以 Git 双亲与 init 引用核对合并。

此次没有原生 Finder、真实 Agent、完整官方交付材料、生产 CI、公开发布或 Human Accept 的新证据；相关待办继续未完成，active Change 继续 Proposed。

### 最终落点前的并发更新

在核对 init 引用时发现其已前进至 ff11924018290bc6addb37bb481d434c92cb8bb2，包含更新检查与下载分离以及 app-update Current 推广。先保存上述已验证的配置整合提交，再将这一并发提交纳入同一隔离整合分支；保留新的 discovery owner 和 Current，补验配置与检查、下载的交汇路径。最终快进步骤在补验完成前保持未完成。

### 并发更新的最终复验

在 80f7b48e4 基础上合入 init 的 ff1192401，冲突限定在更新 owner、测试、界面及配置 delta。保留 AppUpdate 下的 discovery、Host 候选、检查去重与独立下载；启用状态、入口、公钥、时限和逐跳网络约束均来自既有只读配置。下载不会重新检查。禁用配置拒绝检查与下载，原实际 HTTP fixture 证明即使插件留有来源也不发送请求。缺失必要配置由既有构建/Host 解码拒绝，不恢复运行期配置回退。

app-update Current 与 add-macos-app-update 的所有文件保持 ff1192401 原样；本次未另行推广 Current。配置 delta 保留独立检查语义、非回环生产来源及逐跳约束，38 个 Scenario、38 条 coverage 和三个 MODIFIED Requirement 的全部 7 个 Current Scenario 再次核对一致。

- 更新 Host 9/9、退出与更新门禁 20/20 通过；实际覆盖签名下载、并发检查、下载中重查、失败与恢复、安装未定状态保留以及禁用来源零请求。
- Node 错误与命令契约 36/36 通过；原生命令接线为 183 commands / 187 typed calls。
- app-update Current 及 add-macos-app-update、unify-application-configuration、bind-codex-connector-to-sdable-release、deliver-managed-components、enforce-host-execution-boundaries 五个 Change strict 均通过。
- 最终 Catalog Run 2026-10-08T10-24-25-905Z-9ba2f71a，材料摘要 7c66b5769ee17960511ec58348368bc872595a58fb84c5935638b6c2693584a6：source-size 6、typecheck 10、application-configuration 48（23 Node、25 浏览器）、Host 执行边界 2、frontend-build 3 通过。Host 边界继续覆盖全部 7 个编译器正反例。Catalog 本身 55 通过、1 因缺少已暂存真实 Tilt 发布材料跳过，expectedSkipped=false，因此整个 Run 的原始 outcome=failed；未改写其状态或扩大修复范围。

本轮是并发更新交汇路径的复验；首轮完整 Core 22 项、Host 4 项及 Node 1 项已知失败仍按原始执行材料保留，没有把定向通过改写为全套通过。最终操作为将合并提交快进到保持干净的 init；原生、真实 Agent、正式材料和发布的证据边界不变。
