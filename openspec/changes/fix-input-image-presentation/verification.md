# Verification — 2026-10-25

基线为 `init` 的 `0ace5716c4544cf7278db74a97b4623474e9bb43`。施工前除未跟踪的 `.sdable/` 外工作区无改动；本任务没有改写该目录。Current 未推广，未发生 Human Accept、合并、安装或发布。以下证据分别说明浏览器 fixture、Rust owner、真实 Codex 与原生 App 的边界。

## 反例和原因

1. 修复前执行 composer 图片专用浏览器用例，两个用例均失败：Composer 与 user input 都没有实际 `img`。锁定 SDK 的 `AttachmentPrimitive.unstable_Thumb` 仅绘制扩展名；Host 输入事件未携带图片，用户消息 renderer 只收到文本。
2. 已安装 `@sdable/codex-acp@1.12.0-sdable.2` 与实际 `codex-cli 0.164.0-alpha.11.1` 的隔离试验能回答红色，但重启回放的 typed image 数为 0。实际内容仍包含完整图片 data URL，却被转成 `[@image](...)` 普通文字。该次观测不是完整回放通过；原始合成证据保留于 `.test-results/input-image-smoke-installed-connector.json`。
3. Codex 连接器原生 `UserInput.image` 和既有 event-message fallback 在同一个转换边界丢失类型。修复共用无状态 `ImageHistory.ts`，只映射原生图片字段中的内嵌 MIME/base64。外部 URI、本地路径和普通 Markdown 不读取、不推断成图片字节。后续 `change-b8b6fbfd1d4e` 将 Codex Provider 的识别范围扩大到正文中完整且携带可解码内嵌数据的 `[@image](data:...)` 标记；本段保留当时实现边界，普通 Markdown、外部地址和本地路径仍不读取。

## 已通过的检查

| 实际命令 / owner | 结果与证明范围 |
| --- | --- |
| `node quality/material-inputs/playwright-entry.ts composer-submission.spec.ts --workers=1` | 24 passed。真实 Composer/runtime 的图片解码、刷新后 URL 稳定、移除释放、接纳失败后恢复与精确重发；user input 多图、空正文、坏图局部提示、相同来源刷新不重试、换图恢复、pageerror 为 0。 |
| `node quality/run-test-plan.ts coverage` | exit 0，完成 Current Scenario / Catalog 映射投影；不是其中各项已执行或全部覆盖的证明。本 delta 的七个 Scenario 由 coverage.md 单独映射。 |
| `node quality/typecheck.ts` | 13 projects / 1188 maintained sources passed。 |
| `node apps/desktop/.runtime/openspec/package/bin/openspec.js validate fix-input-image-presentation --strict` | passed。 |
| `node quality/node_modules/vitest/vitest.mjs run --config quality/vitest.config.ts quality/cases/contracts/test-catalog.vitest.test.ts apps/desktop/src/features/chat/presentation/messageCache.vitest.test.ts apps/desktop/src/features/projects/useProjectEntrySessionActions.vitest.test.ts` | 3 files / 42 tests passed；Catalog 结构、Scenario 引用及相关缓存/动作契约。 |
| `node tooling/build/src/application-build-context.ts --env test run cargo test --locked -p sdable-desktop --lib agent_runtime::agent_input -- --nocapture` | 13 passed；精确正文、图片独立投影及既有帧边界。 |
| 同一 Cargo 入口，filter `agent_runtime::input_replay` | 21 passed；已返回图片、身份核对、缺失内容、空正文、无消息身份的归属边界及 fake ACP 重启回放。 |
| 同一 Cargo 入口，filter `agent_runtime::input_replay::tests::boundaries::typed_image_only_replay_preserves_order_without_inventing_missing_bytes` | 最终补充缺失和空图片 payload 后 1 passed。 |
| 同一 Cargo 入口，filter `agent_runtime::acp_history_replay` | 6 passed；实际 ACP 消息分组及图片源。 |
| 同一 Cargo 入口，filter `agent_runtime::steering::delivery_tests` | 4 passed；确认注入才显示图片，失败/不确定投递保留输入且不虚构成功。 |
| 同一 Cargo 入口，package `sdable-core`，filter `session::tests::turn_correction` | 3 passed；Core 测试目标完成编译，直接适配的锚点消费者行为未变。 |
| `node connectors/codex/scripts/build-codex-acp.ts` | 连接器实际派生源码 typecheck、34 项上游/派生测试、29 项 owner 测试和 bundle 均通过。保留上游许可和固定来源摘要。 |

初次 Rust 编译发现一处测试调用缺少新增图片参数，补齐后通过。新增浏览器错误观测起初包含 fixture 缺失的品牌图标，随后限定到用户消息图片；全局 pageerror 检查未移除。新增连接器测试先后因错误的 terminal-output mode、将隐藏 bootstrap 当可见输入而失败；已按既有生产者边界修正测试 setup，未改写或绕过这些边界。

## 真实 Agent 及界面消费

实际执行 `input_images_live_tests::real_codex_image_input_preserves_live_pixels_and_observed_history`，通过 `--ignored --nocapture` 显式运行（默认忽略的原因是需要已安装 CLI、登录及网络）。环境变量：

- `SDABLE_CODEX_EXECUTABLE` 指向本机 Codex App 所带 CLI，实测版本 `0.164.0-alpha.11.1`。
- `SDABLE_CODEX_ACP_CONNECTOR` 指向本次构建的 `connectors/codex/dist/index.js`（本地候选标识 `1.12.0-sdable.4`，未发布/安装）。
- `SDABLE_IMAGE_SMOKE_EVIDENCE` 指向 `.test-results/input-image-smoke.json`。

完整命令为：`node tooling/build/src/application-build-context.ts --env test run cargo test --locked -p sdable-desktop --lib real_codex_image_input_preserves_live_pixels_and_observed_history -- --ignored --nocapture`。

临时工作目录只使用生成的 64×64 红色 PNG，禁用 Sdable MCP、拒绝工具权限请求，120 秒 watchdog；真实 Agent 回答 `red`。关闭并重启 ACP Host 后，session/load 返回 1 张 typed image，字节与发送图片完全相同；Core 已接纳的 event 身份验证通过，正文没有夹入图片链接。Steering 能力未获确认，不把这次普通图片请求计为真实 Steering 证据。

随后执行 `.test-results/input-image-render-proof.ts`，将上述真实 live / replayed `SessionEvent` 原样传给生产 `AssistantThread` 的 Chromium fixture。两次均解码为 64×64、图源与提交相同、原文保留、pageerror 为 0。证据为 `.test-results/input-image-render-proof.json` 和 `.png`。这是**真实 Host 输出的浏览器消费验证**，不是原生 App 窗口验证；这些本地测试产物未加入正式交付包。

## 保留的失败与限制

- 扩大到 `composer-submission.spec.ts session-message-queue.spec.ts --workers=1` 的一次运行结果为 28 passed / 19 failed；其中 1 项是上文已修正的新增图片错误计数，18 项来自队列套件。不得把该次运行写成通过。
- 在完全未修改的 HEAD 源码快照运行 `session-message-queue.spec.ts --grep 'ordered rows withdraw|failed withdrawal can retry|click sends an append' --workers=1`，三项同样失败：撤回后旧行残留、`Invalid SessionMessageInput fixture payload`、点击后未出现新队列行。只确认这些代表性失败先于本任务，其余队列失败没有逐一归因，也没有扩展修复。新增的撤回图片解码断言已到达并通过，但该用例的后续旧断言失败，不能记为整个队列用例通过。
- 用户当时已退出 App，未保留原始图片错误。现有诊断日志有嵌套运行时 panic（90801）及 closed store（90508），尚无证据证明它们由图片引起。按名称定位到的旧 App 副本显示 90513，但其构建身份与用户现场不一致，不能据此认定当前 App 失败或恢复。
- 原生 App 的图片显示和批量报错尚未重新验证；其他 Provider 的真实图片重启、真实 Steering 和已中断图片输入的文字修订不在本次完成证据中。没有更改既有文字修订契约。
- 没有数据库结构或持久正文变更：`SessionEvent.images` 是提交/回放展示投影；Core 仍只持久化原有锚点，队列继续使用已有图片字段。没有执行数据版本迁移。
- 完整 Core/Host 套件和完整前端发布构建未执行；本次运行的是上述实际 owner 检查与连接器构建。
