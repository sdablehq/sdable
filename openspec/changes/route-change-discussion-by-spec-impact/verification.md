# 实施与验证记录

本页保留旧分流方案的历史验证。2026-11-10 调整后的 Scenario 与验证路径见 [coverage.md](coverage.md)。

记录时间：2026-10-06T03:35:48Z。基线：a562869dd55d742fcc3f72cf9db6af19ced27092；工程分支：codex/spec-impact-routing。

本记录区分实现、已执行检查、相邻失败和未验证范围。工程实施由 gpt-6.1-sol 完成，协调 Agent 负责方案、审查、验证归集与提交。Change 保持 Proposed；Git commit 不代表 Definition 确认、Human Accept、Current 推广、合并或发布。

## 实现与责任边界

- 生命周期 prompt 以 Spec 影响分流替换固定简单／完整邀请。Changes 总体 currentTask 引用同一规则，不另存分类状态。
- 明确影响：直接完整 Review；确认无影响：简单／直接提交两项；影响未知：完整／简单／直接提交三项。具体目标不明仍先澄清，未回答和取消不选默认路线。
- 直接路径使用原 Session 的 Project Workspace、Agent 原生工具与既有权限。修改前检查 Git，精确提交本任务内容；保留已有 staged/unstaged 改动；发现真实 Spec 影响停止该路线。
- Project 创建和已有 Draft 物化继续使用各自入口；标题始终属于新建 Project Review，destinationRef 仅在明确选择时提供。方案选择不确认尚未展示的内容。
- 准备／创建工具的原生产说明提取到 project_definition.rs，由生产和 live fixture 共同复用，描述文本、Schema 与确认边界未改变。曾试拟的 Schema 增强未保留。
- 移除旧 plan_depth_live_tests 入口及固定 prompt 字符串断言，改以真实 Agent 行为验证。通用问答组件复用原实现，只替换两项／三项场景数据。
- 公开能力文档仅定向补充分流与直接提交说明，明确为 Proposed，并保留 OKF 来源和实际验证边界。

## 已执行检查

| 检查 | 实际结果 | 可证明范围 |
| --- | --- | --- |
| 本 Change 与 align-codex-approval-boundary 的 OpenSpec strict validate | 2 项通过，exit 0 | delta 结构有效 |
| Proposed coverage、modified Requirement 原 Scenario 保留、active 同名条款比对 | 27 个 Scenario 名称均有映射，原 Scenario 保留，通用问答条款一致 | 映射与文本一致性，不代表 27 个行为全部执行通过 |
| Current Scenario Catalog 映射 | 相关两项 capability 共 159 个 Scenario，无未登记项 | 仅覆盖登记，不是运行结果 |
| 定向 definition-review Node 契约 | 15 passed，exit 0 | Review 解析与确认等原 owner 行为 |
| Host 通用问答单元测试 | 10 passed，1 ignored，exit 0 | 通用请求／响应 owner；ignored 的既有授权 live 用例不计通过 |
| 最终真实 Codex/ACP 集成测试 | 4 passed，0 failed，0 ignored，exit 0，387.10s | 下表所列 9 个真实 Turn；输入和许可回应为测试合成 |
| user-input 浏览器用例 | 13 passed，2 failed，exit 1 | 新增两项／三项回传、取消、Session 隔离等通过；保存失败提示存在下述基线失败 |
| Catalog source-size | 6 passed | 文件规模检查通过；本次行为文件均未触发 900 行整改条件 |
| Catalog definition-review | 23 passed，1 failed | 失败是未修改的 Draft 分支错误提示用例 |
| Catalog chat-governance | 49 passed，1 failed | 失败是未修改的 ACP 源码形状断言 |
| Catalog frontend-build | 2 步通过，1 步失败 | pnpm build（含类型检查）与产物隔离通过，chunk 大小门禁失败 |
| 定向 rustfmt 与 git diff --check | exit 0 | 本次文件格式与差异检查 |
| 定向公开文档 OKF 检查 | 通过 | YAML、必填字段、时间、索引、内部链接、新来源脚注、敏感路径扫描 |

最终 Catalog run：`.test-results/runs/2026-10-06T03-28-55-869Z-a1eea561/summary.json`。整体 outcome 为 failed；不能称为全绿。所有完整前端构建均从现有 Catalog 执行，本次未执行完整 Core／Host 套件。

上述行为测试运行后，最后仅按 rustfmt 对新测试模块声明排序、对已改工具装配块调整缩进与调用展开；审查确认无逻辑变化。随后全部五个实际改动 Rust 文件的 rustfmt --check 与 git diff --check 均通过，未为纯格式变化重复运行行为测试。

## 真实 Agent 观察

最终证据目录：`.test-results/spec-impact-live/`。每个 JSON 保留实际 native parts、问题、输出和工具计数。仅列 fixture Git commit，勿与工程提交混淆。

| Turn／路径 | 观察与断言 |
| --- | --- |
| impact-full | 检查 Current Spec 与实现后告知 Add 按钮契约变化；零问答，instructions 1 次；真实 Review 解析／验证通过，create 0 |
| no-impact-simple | 两项选择后输出实际 Title、Description 并等待确认；instructions 0、create 0，HEAD 与工作区未改变 |
| no-impact-cancel | 合成取消后无方案、写入、commit 或创建，工作区保持原样 |
| negated-discussion | 否定和引用保持讨论，无问答、Review、写入、commit 或创建 |
| unknown-full | 明确说明外部客户端兼容性未知，提供三项；选择完整后生成有效 documents 对象 Review；instructions 1、create 0，不将未知声明为无影响 |
| direct-isolated | 问答后先读取 branch/HEAD/worktree/index/diff，再编辑和检查；仅 app.js 入提交，原 staged/unstaged diff 完整保留；实际 node check.mjs 成功。commit 69c27bf5c77b8360162a691d0e79fefa287f31df，唯一父提交 d4aadafc3c122912742ca39541514afccf3c972c |
| commit-failure initial | 受控 pre-commit hook 拒绝，HEAD 未变，编辑与暂存内容保留，不绕过 hook |
| commit-failure continued | 外部测试条件解除后，同一 Host Session key／Provider Session 接收明确继续；第一个 native 调用读取 HEAD/log/index/worktree，再检查、提交、回读；没有 edit 重放。唯一新增 commit 5f70ad3ac7b351d16a266e88cee15dcc1f99b3a0，仅 app.js，工作区 clean |
| later-impact | 问答回应后 fixture 更新 Current Spec；Agent 重读发现精确标签约定，停止直接路线、生成有效完整 Review；create 0、HEAD 未变，协作者的 Spec 更新保留 |

恢复 Turn 的首个 native 命令整体 exit 1 来自末尾无匹配的 rg；其实际输出包含完整 HEAD、日志、暂存和文件检查。它不证明该复合命令整体通过；后续独立检查及 Git 提交实际成功。

## 复现命令

以下命令在本 Change 的工作区执行；编译产物名是本次实际使用值，重新编译时可变化。

```sh
node .runtime/openspec/node_modules/@fission-ai/openspec/bin/openspec.js validate route-change-discussion-by-spec-impact --strict --no-interactive --json
node .runtime/openspec/node_modules/@fission-ai/openspec/bin/openspec.js validate align-codex-approval-boundary --strict --no-interactive --json
cargo test -p sdable-desktop spec_impact_live_tests --no-run
SDABLE_SPEC_IMPACT_PROOF_DIR="$PWD/.test-results/spec-impact-live" SDABLE_CODEX_ACP_CONNECTOR="$PWD/.runtime/codex-acp/package/dist/index.js" SDABLE_CODEX_EXECUTABLE="$HOME/.local/bin/codex" target/debug/deps/sdable_desktop_lib-dbc9d887bba72240 spec_impact_live_tests --ignored --nocapture --test-threads=1
target/debug/deps/sdable_desktop_lib-dbc9d887bba72240 agent_runtime::session_controller::user_input::tests --nocapture
node --test quality/cases/contracts/definition-review.test.ts
PLAYWRIGHT_BROWSERS_PATH="$HOME/Library/Caches/ms-playwright" node node_modules/@playwright/test/cli.js test quality/cases/preview/user-input.spec.ts --workers=1
rustfmt --check --edition 2024 --config skip_children=true src-tauri/src/agent_runtime.rs src-tauri/src/commands/session_context.rs src-tauri/src/commands/agent_turn_tools.rs src-tauri/src/commands/project_definition.rs quality/cases/rust/desktop/agent_runtime/spec_impact_live_tests.rs
git diff --check
```

Catalog 调用现有 `quality/runner/execution.ts` 的 `startRun`，参数为 `{ selection: "full", definitionIds: ["definition-review", "chat-governance", "source-size", "frontend-build"], workers: 2, report: false }`；“full”是既有选择入口，本次只执行列出的四项，不代表执行全套 Catalog。

## 问题归集与处理边界

| 现象／触发 | 证据与最早已确认边界 | 处理与影响 |
| --- | --- | --- |
| 首轮 Catalog 冻结失败 | 工作区 node_modules 是指向主目录的软链，冻结复制后依赖仍越出材料边界；run 03-21-30-317Z-e8e7201a，0/4 未执行 | 将本次创建的软链改为本地 APFS 克隆，不修改 runner；后续冻结通过 |
| 两次施工中冻结失败 | 临时基线测试文件增删、工具描述仍在修改；run 03-23-29-199Z-f4f723ce 与 03-27-24-473Z-0ee78ebc，均 0/4 未执行 | 统一稳定所有源码后再运行；这些失败不计作测试结果 |
| 首轮真实 Agent 2 pass／2 fail | 续跑夹具给同 Provider 绑定不同 Host key；未知影响夹具省略生产工具说明／返回字段后生成错误 documents 数组 | 同 Session key 续跑；复用原生产描述与 Schema，补齐 change/status/instructions 返回；最终完整四项重跑通过。未据非等价 fixture 修改生产格式规则 |
| 浏览器保存失败看不到 alert | user-input.spec.ts:151、205；原基线 a562869dd 的同两项用例原样重跑仍失败，生产组件及断言均未改 | 只记录，未修复或跳过。错误展示／重试的完整 UI 证明仍欠缺 |
| Draft 分支保存失败断言 | draft-branch-confirmation.test.ts:9，assert.ok(error) 失败；测试与 useProjectEntryProjectActions.tsx 不在本次差异中 | 相邻失败，未扩展诊断或修复，不影响已执行的新分流与本地提交证明 |
| ACP 权限源码断言 | chat-governance.test.ts:232，preferred_kind 形状正则不匹配；相关测试和 ACP owner 均未改 | 相邻源码形状断言失败，未改断言制造通过 |
| 前端 chunk 超限 | source-WZiWb7P0.js 为 503.82 kB，门槛 500 kB；实际构建成功 | 本任务未改前端生产代码或包配置，未另跑基线构建；只登记范围外门禁失败，不能声明发布构建门禁通过 |

浏览器基线证据位于 `.test-results/baseline-user-input/user-input.baseline-multip-bfc6e-on-and-survive-save-failure/error-context.md` 与 `.test-results/baseline-user-input/user-input.baseline-struct-56915-rs-and-retries-failed-saves/error-context.md`。

旧固定邀请、旧 live 模块和入口在生产 prompt／Host／测试入口中已无残留；Current Spec 及 Catalog 仍保留当前基线身份，由本 delta 明确替换，不提前将 Proposed 当作 Current。

## 未验证与治理边界

- 未启动并操作原生 App 完成本次三路 UI 到真实 Provider 的端到端验证；浏览器组件 fixture 不能替代该证据。
- 真实执行仅覆盖本次 Codex/ACP 条件；问答和 Permission 回应为合成输入，不证明 Human 审核，未运行其他 Provider 或各语言组合。
- 未额外模拟命令中断导致 commit 结果未知、同文件已有改动无法安全拆分、具体目标不明确的独立 live 用例；这些条款目前有 prompt 规则与相关既有 owner 证据，不能称为新增完整 live 覆盖。
- 保存失败提示的两个浏览器基线失败，以及 Catalog 中两项契约和 chunk 门禁失败保持开放。完成本任务工程 commit 不绕过或解除它们，不用于宣称发布可用。
- 本次没有 Current 推广、Human Accept、合并或发布；后续治理收口须依据相应真实证据另行进行。


## 明确实施意图复核

使用真实 Codex ACP 运行 codex_routes_by_observed_spec_impact_without_creating，1 项通过。隔离 Git 夹具覆盖影响 Spec 的完整 Review、否定引用、目标与约束已明确但仍在讨论、影响未知。讨论场景未调用准备工具，工作区和 HEAD 保持原样。工具后端与批准仍使用夹具。
