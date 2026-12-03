# TypeScript 迁移中发现的旁路事项

本记录保存迁移时遇到的静态迹象与独立基线复核，不定义产品行为，不表示原生验收已经执行。按本次任务范围，这些事项没有修复；本次仅保留类型标注、源码入口迁移与必要构建接线。

| 位置 | 观察 | 后续独立验证 |
| --- | --- | --- |
| `quality/checks/verify-subagents-native.ts` | 既有原生脚本读取 `list_agent_events` 返回值的 `events`，当前 `AgentEventPage` 类型声明的是 `messages` 和 `governanceEvents`。 | 对照真实 Host 返回与父子 Turn 持久事件，确认验收脚本的协议期待。 |
| `quality/checks/verify-storage-compatibility-native.ts` | 既有诊断证据写入 `message` 字段，当前 `StartupDiagnostic` 使用 `summary`。 | 确認原生诊断证据是否遗漏了用户可见摘要。 |
| `quality/checks/verify-change-history-native.ts` | 既有 `save_agent_intents` 测试载荷未填写 `subagentModelPreference`。 | 单独核对 Host 的缺省语义和脚本预期；本次不补字段或改变偏好。 |
| `release/storage-writers.json` / `src-tauri/src/service_bundle.rs` | 既有 Service Bundle 写入摘要与扫描结果不一致；从本次开始的 Git 基线读取原始文件，得到相同的不一致。 | 独立复核既有写入行为与登记摘要；本次保留该条目，只更新迁移涉及的 TypeScript 写入条目。 |
| `scripts/preview-record.ts` / `scripts/stage-preview-capture.ts` | 既有录制模块导入相邻 `build-cache.mjs`，但分发暂存步骤没有复制该依赖；Git 基线包含同样的导入与缺失。 | 单独验证已分发录制入口及完整依赖图；本次不补发文件或改写录制路径。 |
| `quality/cases/runtime/service-bundle/native.test.ts` | 原有 helper 在子进程失败时只读取 stderr，但既有 entry 将结构化失败写到 stdout，造成 3 项断言只收到空 Error。已将原始 runtime、stager 和测试从 Git 基线 `5d86ec1dd` 独立解包并执行，同样 3/3 失败。 | 独立修正测试传输边界并验证结构化失败、setup 和 start 失败恢复；本次保留原断言及运行逻辑。 |
| `quality/cases/preview/chat-capability-views.spec.ts` | Capture 错误详情用例预期带有 Error: 前缀，现有界面输出不带前缀；原始 Git 基线 `5d86ec1dd` 的源码和测试独立执行复现同一失败。 | 独立对照错误投影的 Current Spec 与用例期待，决定应调整哪一层；本次保留原断言。 |
| `quality/cases/preview/execution-workspace.spec.ts` | 历史 Runtime 错误用例预期 Preview 中没有 alert，现有界面出现 1 个；原始 Git 基线 `5d86ec1dd` 独立执行复现同一失败。 | 独立核对历史错误与当前 Preview 状态的责任边界；本次不修改界面逻辑或断言。 |
| `quality/cases/contracts/remove-button-purpose.test.ts` | 文件没有声明可执行的 `test`，只有导入和源码读取 helper。 | 单独审查该文件的覆盖意图与 Catalog 证据；本次不增加断言或宣称已有用例通过。 |
| `quality/catalog/definitions.json` / `workspace-runtime` | Current 1493 个 Scenario 均有绑定，但其中「Tauri 静态资源完成后再编译」「新环境不复用过期准备结论」「自定义镜像内执行 Setup 和 Start」的绑定尚不可执行。原始 Git 基线和当前投影得到完全相同的 3 项待维护记录。 | 单独完成这些场景的真实执行接入；本次不把关联计作已执行证据。 |
| `quality/cases/contracts/change-operation-isolation.test.ts` | `resume and acceptance semantic preflights share the verified Attempt basis` 的既有源码断言漏匹配 `&frozen.principle_keys`；原始测试和未修改的 Rust 调用具有同一差异。 | 独立核对 Scenario 与源码契约断言；本次不删掉该断言或改写 Rust。 |
| `quality/cases/contracts/enum-mapping.test.ts` | `production tool names reject strings while enum registration compiles` 直接调用 `rustc` 时无法链接 `sdable_core`，报 E0433；原始提交相同命令同样失败。 | 独立修复测试的真实编译依赖接线；本次只更新类型生成工具路径。 |
| `quality/cases/contracts/tauri-application-identity.test.ts` | `Human and Agent Bundle requests omit and reject the retired path` 的既有 helper 读取 stderr，但原 entry 把结构化失败写到 stdout，与上面的 Service Bundle 原生用例属于同一测试传输边界。 | 和同根因的 3 项 Bundle 用例统一处理；本次保留原断言，验证实际暂存后的分发入口。 |
| `quality/cases/contracts/native-channel-lifecycle.test.ts` | deadline 用例间歇产生 `unhandledRejection: Cua session ended`：迁移后单独 Catalog 步骤曾失败；当前定向重复第 6 次复现，独立导出的原始 `5d86ec1dd` 第 2 次复现。最终完整 Node 回归中该用例通过。 | 单独审查原有 deadline 与清理时序；本次不调整超时、不重试掩盖原始失败，也不把一次通过视为问题消失。 |

Catalog 读取边界和原生脚本运行逻辑中曾误带的附带修改已按明确批准撤回；Catalog 原有 `validateDefinitions` 和保存时校验继续保留。原生传输函数及 Catalog 读取函数经去除类型后的 JavaScript 对比，与任务开始时的 Git 基线一致。
