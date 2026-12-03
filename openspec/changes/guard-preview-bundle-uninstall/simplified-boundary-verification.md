# 简化 Preview 运行边界实施记录

日期：2026-10-03。状态：Proposed；本记录区分代码、受控进程、实际运行器和真实 Agent 证据，不推广 Current，不推断 Ready 或 Human Accept。

## 实施范围

- Host 复用既有资源 owner、出生身份核验、写入 lease、登记后放行、正常等待及显式强制策略。删除容器执行字段、Host 容器清理器和 App 内 Swift 适配器；资源调用协议 v2 拒绝 v1 及旧字段。
- 持久资源记录保持原 v1 格式及结算不变量。历史容器字段仅用于准确读取旧生产者事实；新执行不产生或消费容器清理身份，没有用户数据转换。
- Web Bundle 独立交付 `preview-host/sdable-preview-host`。Containerization 0.40.1 的共享镜像/内核与每次运行的可写实例分开；浏览器 worker 的 TMPDIR 位于其运行目录。
- 正常退出沿既有 EOF/finally 或 SIGTERM 级联。Host 完成范围限于已登记执行单元及当前操作要求的目录处理；异常退出后未登记、已脱组后代零残留不在支持范围。
- 同步 guard-preview-bundle-uninstall、unify-managed-process-execution 及相关 Web/监督 active Change 的责任说明；Current 未修改。

## 实际执行

全部命令在独立 `codex/preview-run-boundary` worktree 执行。测试使用本 worktree 的编译产物、临时资源目录和固定依赖；未安装新 App，未更改正式 Project/Preview 数据。以下行互有重叠，不相加作为唯一测试数。

| 检查 | 实际结果与范围 |
| --- | --- |
| `node scripts/build-app-runtime.ts` | 通过；准备 Tilt、OpenSpec、MCP Host 与 App notices，没有执行 Swift 构建。 |
| `cargo build --locked --offline -p sdable-desktop --no-default-features` | 通过；产出实际资源 Host CLI。编译仍有 unused/dead-code warnings，不把它们写成零告警。 |
| 同参数 `cargo test ... --lib resource_owner` | 21 通过；登记门闩失败、出生身份、租约、旧代次隔离、正常待关闭/显式重试、历史容器 fact 结算及 helper 恢复。 |
| 同参数 `cargo test ... --lib preview_` | 82 通过，5 项环境依赖测试忽略；包括缺 Bundle/Node 的 Host 关闭、EOF 等待、浏览器 TMPDIR 和 Bundle 协议拒绝。忽略项不算通过。 |
| 同参数 `cargo test ... --lib resource_import` / `service_bundle` | 分别 3、9 通过；真实来源读取、未知来源拒绝、旧结果不结算新运行及缺包恢复。 |
| 同参数 `cargo test ... --lib preview_runtime::tests` | 最终 2 通过；probe 必须显式收到 runtimeRoot，并拒绝不兼容运行器协议。 |
| Node cascade、process-group、preview-startup、native、environment 定向集成 | 23/23 通过；新用例确实让 child 建立独立进程组，Host 通知 parent 后由 parent 转发并等待 child，未以同组广播代替级联证据。使用本 worktree 的资源 Host 与 writer-lock 二进制。 |
| `node --test quality/cases/scripts/release-packaging.test.ts` | 4/4 通过；隔离打包 fixture 的 Web tar 包含运行器与 Swift notices，Tauri 不含这些 Swift 包，App 不调用旧 stager。此项是打包集成，非签名发布产物验收。 |
| `node quality/typecheck.ts` | 最终通过：4 个 TypeScript project、690 个维护源码。 |
| `node scripts/build-preview-web.ts` | 真实 Swift release 编译及 entitlement 签名通过；使用锁定的 Containerization 0.40.1，未用 parse-only 结果代替编译。 |
| Web 运行器 `probe <隔离 runtimeRoot>` | 真实运行通过：macOS/arm64、protocol v2、ready=true；首次 kernelReady=false。 |
| `node .test-results/preview-run-boundary-native/verify-container.mjs` | 真实 Containerization VM 验证通过，2026-10-03 10:08:18–10:08:23 UTC：读取临时 Workspace 并提供 HTTP；实例磁盘在 run 内且不在共享 store；正常停止后同目录新代次重启；移除测试 Bundle 后 Host 正常 SIGTERM 仍完成 guest 退出和实例删除；另一登记运行继续存活。最终两个测试资源均确认 stopped。 |
| `node quality/checks/check-preview-browser.ts` | 真实 Playwright 检查通过；覆盖同 Page、Human/工具交互、Capture、独立实例、EOF 停止和重新启动。它不是原生 App 或真实 Agent 验收。 |
| `cargo test --locked --offline -p sdable-desktop --no-default-features --lib codex_acp_web_preview_keeps_one_page_across_human_and_agent_turns -- --ignored --nocapture` | 用户明确授权后执行，1/1 通过，66.56 秒；使用已配置的 Codex ACP connector 与 Codex CLI，在独立临时目录验证真实 Agent 工具与 Human 操作同 Page。该场景不证明缺包停止或升级后 Agent 首次启动。 |
| OpenSpec `validate <change> --strict --json` | guard-preview-bundle-uninstall 与 unify-managed-process-execution 通过。 |
| Scenario coverage 与完整 Requirement 保留 | 67 个本 Change Scenario 均有验收映射；7 个被检查的 MODIFIED Requirement 未丢失任何 Current Scenario；四个受影响 Current 能力的 189 个 Scenario 均有 Catalog 映射。映射存在不等于全部实际通过。 |
| 格式、文件边界及旧入口检查 | `git diff --check` 与修改 Rust 的 rustfmt 检查通过；最大修改行为文件 791 行。旧执行入口/adapter 注入不存在；旧关键字仅保留在拒绝测试和明确的历史数据读取中。 |

## 编译与验证中修正的问题

首次 Host 编译因隔离 worktree 尚未准备 OpenSpec 构建资源而中止；执行本地 App staging 后重跑通过。集成审查发现 Bundle 曾输出 `runDirectory` 而 Swift 消费 `runtimeDirectory`，已统一为既有消费字段。为单个字段断言抽出的额外 helper 造成 readiness 类型收窄丢失，随后撤回该不必要抽取，保留原单一校验/构造路径；最终类型检查通过。未保留读取 Swift 源码匹配声明写法的测试。

首次真实容器验证在准备阶段超过测试配置的 180 秒，没有 listening 事件或 guest 日志；失败后两个测试资源均确认 stopped。此时 Alpine 已进入镜像缓存，固定 `vminit:0.40.1` 尚未进入镜像索引，运行器还没有创建私有实例目录。保留首次失败记录，并通过原 `pull-image` 命令独立完成测试材料准备，不修改生产超时策略或跳过 readiness 断言。

初始化镜像独立下载第一次报 `HTTPClientError.remoteConnectionClosed`，随后同命令重试成功。下一次容器已启动并报告 listening，但测试选择的 Alpine 镜像没有 `busybox httpd`；仅将临时测试服务器改为该镜像已有的 `nc`，读取同一 Workspace 页面并保持全部断言，最终场景通过。首次超时与测试命令失败分别保留在本 worktree 的 `.test-results/preview-run-boundary-native/evidence.prepare-timeout.json` 和 `evidence.fixture-command.json`，最终结果为同目录 `evidence.json`；这些本地测试材料不是正式 Evidence 或发布产物。

## 未完成的证据与附带问题

- 真实 Codex ACP Agent 路径首次在执行前被自动审批审查拒绝，理由是需要明确授权将临时测试页、工具结果发送到 Codex 服务。用户随后明确回复“允许这次验证”，同一测试获准执行并通过；没有扩大测试数据与任务范围。
- 原生 Tauri 窗口/已安装 App、真实 Host 重启、完整容器故障/恢复矩阵与签名发布均未声明通过。保持现有 live 验收任务未完成。
- 全仓 Current coverage 有 33 个未映射 Scenario，位于 application-settings、application-visual-system、behavior-catalog、principle-management 和 project-management。本轮 Current 与既有 coverage binding 未改，只在原 core 定义接入新集成用例；该既有缺口不属于本轮修复范围。
- App notices 报告 `is-mobile@5.0.0` 缺少包根许可证文本，runtimeGaps 为零。没有补造来源或运行严格发布成功声明；本轮未新增该依赖。
- 原删除失败现场中“已有 settled、缺少 owner/process 身份”的历史目录未转换、未伪造 owner，也未修改正式用户数据；仍按既有未知归属规则拒绝。它需要独立授权的历史来源处理。
- 目录审查确认：既有 `/sdable-runtime` 可写挂载覆盖同次运行目录，因此 guest 可见该 run 的实例磁盘。本轮“私有”约束是跨 run 归属和共享缓存分离，不新增不可信 guest 的文件隔离保证；缩小该既有控制挂载涉及单独的文件/进度协议调整，本轮未扩张施工。

本记录不以进程信号已发送、单个 Service stopped、fixture 通过或 Git commit 代替整组完成与正式验收。
