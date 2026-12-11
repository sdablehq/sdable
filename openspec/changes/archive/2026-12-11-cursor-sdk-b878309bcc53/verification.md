# 验证记录

## 实施范围

- Cursor 从 ACP 运行入口替换为本地官方 `@cursor/sdk`（1.5.6）。Host 在 `OfficialSdk` 执行路径下按适配器持有 SDK 绑定；ACP 的 Cursor 启动配置、参数化会话选模、模型读取与关闭语义已删除。
- `sdable-cursor-sdk.mjs` 作为本地 SDK 桥：`--version`、`status --format json`、`login`、`models` 与 `serve`（JSON 行协议）。Settings 的检测、账户状态与目录都经该桥读取 SDK 自身结果，不再执行或读取 Cursor CLI/IDE。
- 目录与档位：桥的 `models` 原样输出 SDK 目录（`displayName`/`parameters`/`variants`），Host 的 `read_catalog` 是唯一映射点，保留完整模型 ID、原生值与 reason/speed 维度；速度只编码在模型标识时不产生速度维度。正式发送前以 SDK 目录解析 `{ id, params }`，无法应用或拒绝时在派发前返回配置诊断。
- 输入：用户正文、附件和 Sdable 补充按同一逻辑提交；补充以 `<sdable>` 帧置于正文之前，图片以 SDK image 载荷附加。带序图片位置无法由 SDK 承载，在任何写出前拒绝。回放使用 Sdable 自有用户事件，保留可见原文。
- 权限：SDK 没有交互式审批，自动 reviewer 未经证实，因此只允许 `FullAccess`（`autoReview: false`、sandbox 关闭）；其他意图在启动/派发前拒绝。
- 工具：Host 为 SDK 会话建立既有 Provider MCP 监听与桥，向 SDK 提供 `sdable-mcp-host.mjs` 的 stdio MCP 服务器，动态工具（含 Evidence Review）沿同一桥工作。
- 同轮追加：对活动 run 调用 `run.steer(text)`；`complete_delivered` 确认投递。桥用单一关联规则：只考虑本 run 中 `seq > claim.afterSeq` 且未被归属的持久 `user` 事件，按 seq 顺序与 claim 文本匹配；首条输入固定跳过并记录 `initialSeq`，已归属 seq 不再参与，同文输入依次定位，重复通知只结算一次。回执先到或事件先到都等待持久事件；位置缺失时保留已知投递并抑制重发。`revert_to_followup`/排队按原队列结算；无法从原记录证实时保留未知且不重发。宿主按 claim 身份持久化 `afterSeq`，重启后先查原记录并跳过首条输入，不重发同一输入。
- 停止/恢复：取消经 SDK `run.cancel()`，自首次取消起最多等待 30 秒，迟到输出不延长期限；部分输出标记未完成。Session 以原 agent ID `Agent.resume` 恢复，历史读取为 resume-only。

## 执行结果

- `openspec validate cursor-sdk-b878309bcc53 --strict`：通过。
- Host `cargo check --tests`：通过（定向编译）。
- 桥协议与定位测试：`quality/cases/contracts/cursor-sdk-bridge.vitest.test.ts`（6 项）与 `cursor-sdk-bridge-process.vitest.test.ts`（7 项）通过；后者用夹具 SDK 驱动真实桥进程，覆盖原始目录 schema、先回执后事件、连续同文、重复 claim 不重发、steer 失败后的重试按 afterSeq 跳过首条输入并定位到实际追加事件、桥重启后的持久 claim 冷读、已交付但位置缺失不重发、停止后 revert，以及登录动作改变 SDK 认证状态。
- 本地真实 SDK：`sdable-cursor-sdk.mjs --version` 返回 `1.5.6`；`status --format json` 返回 `{"isAuthenticated":false,...}`；`models` 在未登录时返回 `authentication_required`。SDK 模块可在 Node 24 下加载。
- `cargo test --lib cursor_sdk::`：15 项通过（7 项目录/输入单元测试、8 项桥进程/契约测试：流式完成、终态失败、取消、steering 回执、桥输出到 Host 目录解析、单链路 sidecar models 到 Host 解析、非 FullAccess 与带序图片在 agent/send 前拒绝）。
- 受影响 Host 模块定向测试：permission 18、provider capability 3、integration 7、runtime discovery 2、availability 4、protocol 27、SDK contract 12、first discovery 4、connection projection 14、ACP closing 8、steering 32、opencode steering 11、agents 32、model switch 5、connection shutdown 10，全部通过。
- `pnpm typecheck`、provider-ownership 检查：通过。评审指出的目录 schema 不一致与持久 claim 关联未按游标/已归属过滤已修复并补充定向测试。
- 认证来源隔离：在隔离 HOME 中放置 Cursor CLI 配置与 IDE 状态，桥 status 仍返回 logged-out，models 仍返回 authentication_required；安装的 CLI/IDE 状态未授予 SDK 能力。
- 真实 SDK 1.5.6 的登录动作未执行（无凭据）；登录后状态切换由夹具 SDK 观察，真实账户登录后复查仍未验证。

## 未验证与限制

- 当前环境 `~/.cursor/sdk` 无登录凭据，`CURSOR_API_KEY` 未设置，因此未执行真实模型的选模、首发、两次同文追加、停止、重开与续聊；也未启动原生 Sdable App 做端到端验收。
- Cursor 安装的 CLI/IDE 状态不作为 SDK 能力来源；未登录时 Settings 显示账户缺失，需在 Settings 完成 SDK 账户登录后重试。
- 仅 `FullAccess` 可用于 Cursor SDK；`RequestApproval` 需要交互式审批而 SDK 不提供，`ApproveForMe` 需要已验证自动 reviewer 而当前未证实，两者均在派发前拒绝。
- 带序图片位置无法承载，按不适用拒绝；普通尾部图片可用。
- 未运行全量测试；专项检查之外的回归未执行。
