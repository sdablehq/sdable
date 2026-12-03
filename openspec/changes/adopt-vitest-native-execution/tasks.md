# 有限批次与文件所有权

用户最新顺序：推进时遇到不完善的旧测试设计、源码形状断言或旧架构约束可记录后绕过；各批先验证新路径必要契约，全部升级完成后再补一次全量测试。绕过不等于通过，不自行修复无关产品问题。

每批 fresh 施工 Agent；主 Agent 验收后由独立上下文 CR 检查，再由主 Agent 形成仅本批 commit。以下工程计划不是 runtime registry。

- [x] 1.1 在独立 worktree 核对 Current/active Change 与 Vitest 文档。
- [x] 1.2 枚举所有 JS/TS 测试、资源线索、Catalog 调用方、旧通用机制与必要保留边界。
- [x] 1.3 完成归集设计；主 Agent 独立复核 243 个文件，无遗漏、额外项或重复。
- [x] 1.4 独立上下文 CR 未发现阻止本批提交的问题；由主 Agent 完成 staged diff 审查与工程提交。
- [x] 2.1 原生执行最小闭环：quality/vitest.config.ts；Catalog/RunSummary adapter enum 与生成类型；repository/execution-budget 接受原生选择参数、保留 Run 执行控制；step 直接启动冻结 Vitest CLI，薄 reporter/reader 使用官方结果。现有 execution 相同 step 共享、material、预算和进程清理直接复用。Run store 契约迁移到原生命名发现并删除原 Node 文件与绑定；新执行契约组不误收未迁移 Node/Playwright。维护生成器留所属 3.3 批同步切换，共用 Node adapter/reporter 留到最后消费者迁完后删除。
- [x] 2.2 施工 Agent 实跑隔离冻结 fixture 的正式 Run，证明成功、断言/TSX 加载/collection/unhandled/empty/native timeout、局部 retry 聚合拒绝、独立完整 attempts、多 Definition 同一 step 去重、取消/强杀清理、v3/v4 报告读取；主 Agent 已独立完成矩阵复验；随后选择投影的 P2 修正由真实 focused 测试和类型检查验收，证据阶段见 verification。未声称 native App 或真实 Agent 通过。
- [x] 2.3 独立上下文 CR 发现的一项 P2 已在原生选择投影边界消除；定向复审无剩余阻塞项。主 Agent 核对旧组入口退出、历史读取范围、staged diff 与工程提交。
- [x] 3.0 首个部分重叠的 Vitest selection consumer 迁入前，以 Vitest 原生 TestSpecification 选择并合并执行，向多 Definition 回投同一 case；不得复用 Node stepUnits 分文件机制。第 2 批只证明同一 native step 的执行去重。3.0 当前支持 single-step/repeat=1/continue、无锁无 Provider 额度、相同执行与资源语义；group 使用一次原生 collection/run 与逐选择完整性投影，已完成主 Agent 验收与 fresh 独立 CR，证据与未验证边界见 verification。
- [x] 3.1 Pure TS 组：按 inventory 的资源扫描核对实际无资源测试；apps/desktop 相邻纯逻辑、quality/cases/catalog、workbench 纯投影及 contracts 纯转换测试。改用 Vitest 原生发现/筛选/mock，不按目录一概视作 pure；同步 Catalog 删除旧选择参数，并按源码包 owner 补足测试依赖，独立验证 package resolution/typecheck。
- [x] 3.2 React 组：acp-plan-activity、presentation/rendering 相关 contracts 与 desktop 测试；移除临时 esbuild bundle，原生 Vite/React 加载。新增 DOM 环境仅限真实 DOM 消费者；SSR 不为方便引入浏览器模拟。包依赖/项目环境由 owner 声明，真实源码位置解析和 typecheck 独立验证，不借别名/hoist/临时 bundle 兜底。
- [x] 3.3 文件/进程/Provider 组：tooling/build、packages/service-runtime、connectors/codex、previews/tauri、sidecars/npm、quality/cases/scripts、runtime、runner、maintenance、fixtures；按真实 import/资源需要细分 fixture，不能只按路径。所有 inventory 标记 fs/process/env 的 pure 候选在此之前复核；构建上下文与产物来自 owner 声明；存储历史字节固定。维护真实 Agent 路径独立验收。
- [x] 4.1 全仓零残留审查：node-test 可执行 adapter、Node CLI parser、node-reporter、sharedNodeFiles/stepUnits、手工 React bundle、生成 node:test 的 prompt/template、旧包脚本与预算选项；历史材料/历史 reader 分别列明保留原因。
- [x] 4.2 全部升级完成后的全量测试与相称 Catalog 验证、OpenSpec 校验、coverage、类型/产物边界；逐项保留已知失败与 native/真实 Agent 缺口，独立 CR 后最终工程收束。

第 2 批共同接口先收敛，第 3 批按上述依赖顺序执行，禁止多个 Agent 修改共享执行规则。每组 replacement commit 不留新旧可达双轨；未迁移组继续原执行器直到所属批次；禁止同一已迁移组保留旧入口或 fallback，共用残余在第 4 批最后消费者迁完后删除。新发现先加入同根因归组，再变更计划，不现场补特判。

第 3.1 批已完成主 Agent 验收与 fresh CR：63 个 pure 候选实际迁移 61 个（原位置使用 `.vitest.test.ts`）；`module-errors` 的 nativeContracts 启动 Cargo，`storage-compatibility` 读取历史 fixture，两项归 3.3。其余实现、Catalog 与验证见 verification 的第 3.1 批记录。fresh CR 发现的 connector 构建入口遗漏已由全新 Agent 修正，并经主 Agent 独立验收及另一 fresh CR 复核；详情见 verification。

第 3.2 批施工范围已落实为 19 个文件（18 Node/SSR + 1 原生 Chromium）；另 3 个真实构建/进程候选归 3.3。配置/fixture/Catalog 接线及真实验证见 design/verification。3.2 已完成主 Agent 独立验收与 fresh CR，由主 Agent 工程提交；旧失败和全量验证限度见 verification。


3.3a 冻结输入与构建准备 owner 已完成主 Agent 独立验收与 fresh CR：三项原生测试、声明输入与实际构建选择收敛，由主 Agent 工程提交；3.3 整体保持未完成，继续后续资源子批。

3.3b 构建与历史材料 owner 的 23 个旧入口已原位置迁移，包依赖、原生 project、Catalog steps 与共同官方 CLI 启动器同步；真实矩阵和冻结 Step 证据见 verification。已完成主 Agent 独立验收与 fresh CR，由主 Agent 审查 staged diff 后工程提交；3.3 整体保持未完成，继续 Service/Preview 资源子批。

3.3c 的23个真实资源入口已同位置替换，原生生命周期、service-runtime依赖/project、Catalog steps同步；已完成主 Agent 独立资源复验、冻结材料核对及 fresh CR，由主 Agent 工程提交；3.3整体保持未完成，继续npm/MCP/native入口子批。

3.3d六个npm/MCP/native旧入口已原位置替换，Host原生验收消费者一次官方Vitest CLI串行发现三文件；施工冻结等待主Agent验收与fresh CR，尚未commit。3.3整体继续保持未完成。

3.3d 已完成父级独立矩阵、当前Host编译、冻结材料核对及 fresh CR；六个旧入口及Host消费者替换由主Agent审查staged diff后工程提交，3.3整体仍未完成，继续维护生成器和Runner尾批。

3.3f 先于 Runner 尾批关闭维护旧 producer：prompt、源码校验、不可变命名与 Catalog binding 一起切换；service/live 原位置替换，discovery 与生成材料类型豁免同步。旧材料保留，旧绑定显式不适用。证据见 verification；3.3 仍未完成，尚未父级验收或 commit。

3.3f 已完成父级33/33机械复验、正式冻结26/26及材料字节核对、真实Agent正反例与恢复证据核对和fresh CR；由主Agent工程提交。3.3整体仍未完成，继续Runner/Catalog尾批和旧执行器统一退役。


3.3e / 4.1 尾批19入口及当前旧执行控制面已施工替换，历史读取类型隔离；focused、正式冻结与父级验收状态见verification。3.3与4.1勾选须等父级验收/fresh CR；4.2最终全量由父级统一执行，本施工Agent不提前声明完成或提交。

3.3e / 4.1 已完成父级13/13独立复验、真实test-workbench冻结149 case+1 process step通过、全部当前源码字节与旧入口核对，以及fresh独立CR无actionable findings；主Agent审查staged diff后工程提交。初始157个Node入口均已替换，历史读取与范围外Playwright/browser owner保留。4.2保持未完成，随后统一执行最终全量。

4.2 已完成全仓原生 Vitest 与 full Catalog 的实际执行，以及 catalog 预算修正的冻结复验：首步 9/9 passed、226839ms；定向 Run 保留既有 Scenario basis 失败（44 passed/1 failed）。全量50项状态、失败归集与未执行边界见 verification 最终记录。全新独立 gpt-6.1-sol CR 无 actionable findings，严格 OpenSpec 校验再次通过；主 Agent 审查 staged diff 后以仅含本批4文件的 commit 收束。勾选表示完成用户授权的验证、失败记录与工程收束，不表示全部检查通过、Ready、Human Accept、合并或发布。
