# Codex 队列 Steering 修复

初次源码提交时状态：Proposed；2026-10-17。以下保留当时的 Codex steering 连接材料、能力协商及队列消费证据；后续安装与 Current 状态见文末。

## 问题归集与责任边界

| 现象 / 触发条件 | 证据与最早错误边界 | 修复与验证 |
| --- | --- | --- |
| Codex Turn 运行时，pending 消息上没有「调整方向」 | `SessionMessageQueue` 正确按 Host `steering.supported` 隐藏；`negotiated_steering` 却要求 Codex peer 名为上游包，实际构建重写为 `@sdable/codex-acp` | Host 比较实际已安装包名和版本，继续校验既有精确支持记录及安全空闲协商；真实初始化身份进入邻近测试 |
| 当前派生 Connector 不能宣称安全空闲 steering | 固定上游 1.12.0 的 `performSteeringRequest` 在无活动 Turn 或注入竞争失败后调用 `startNewTurnFromSteering`；当前 patch 只处理上下文观测，未声明 `hostOwnedIdle` | 在既有 Connector owner 消费 Host 已发送的显式 `_meta.steering.idleBehavior=promptRequired`，复用原 `SteeringQueue` 与 native `turn/steer`；仅扩展调用在空闲或明确无活动 Turn 时返回 `promptRequired`，未知错误保留 unknown；未请求扩展时完整保留上游默认路径 |
| 历史本机安装仍无能力验证记录 | 当前安装为 `@sdable/codex-acp@1.12.0-sdable.1`，仅有 `artifact.json`，没有 `support.json` | 不为历史安装补造证据；用新唯一派生版本验证精确材料，记录可供现有目录消费的真实证据。源码修复不等于当前运行中的 App 或 Connector 已更新 |

Core 已拥有持久认领、FIFO、Turn 结束回退到 pending/paused，以及不确定投递禁重放；UI 只消费 Host 投影。这些 owner 和恢复语义不另建实现。

包装边界采用 ACP 已有扩展 metadata 和能力声明。固定上游的 Steering 测试原样运行，SDable 扩展另有生产入口测试；不能通过改写上游断言掩盖默认能力回归。此前考虑删除自动新开 Turn 的方案已撤销。

MCP v2 请求隔离方案处理工具桥接，不替换本次 ACP `_session/steering` 入口。两者在 Session/Turn owner 与最终集成验证上复核交集，本次不修改 MCP 桥接、取消或目录发布机制。

## 验证

基线：`init` / `3f438cb5cf474b78232b7c3357a280cd7436a2c1`。以下为 2026-10-17 本次实际结果。

| 验证 | 实际结果与边界 |
| --- | --- |
| `node connectors/codex/scripts/build-codex-acp.ts` | 派生源码及 examples 严格类型检查通过；固定上游 `steer-events.test.ts` 与 `SteeringQueue.test.ts` 原样执行，加上 5 项显式扩展测试，共 17 passed；原有 ContextObservation 4 passed。首次新增类型接线失败已修正，未修改上游测试断言。 |
| 本地 `package.ts` | `@sdable/codex-acp@1.12.0-sdable.2` 已打包，保留上游 LICENSE、PROVENANCE 与完整依赖 license manifest；未发布 Registry。 |
| 真实 Codex 协议 | `codex-cli 0.155.0`、Node `v24.15.0` 与实际 `.2` 制品：初始化声明 `hostOwnedIdle`；运行中返回 `injected` 且模型输出注入标记；前后空闲均为 `promptRequired/noRunningTurn`；未带 opt-in 时返回 `startedNewTurn` 且模型输出默认路径标记。原始结果 `.runtime/steering-native-proof/result.json`。这只证明该精确客户端与连接器，未扩大为其他客户端版本或已安装 App 的证明。 |
| Host 生产代码 | `application-build-context.ts --env test run cargo check --locked -p sdable-desktop --lib` 退出 0；保留原有 warnings。日志 `.runtime/steering-host-check.log`。 |
| Host 邻近 steering 测试 | 未执行：完整测试二进制编译被 29 处基线错误阻塞，包括旧 fixture 缺 `diagnostic`、`validate_accept_openspec` 旧引用及 `inspect_components` 旧返回类型。相关文件与 `init` 相同，本次未改。用户明确指示“忽略测试错误，允许直接提交”，因此保留失败与未执行状态后提交，不修复这批无关文件；生产编译通过不替代这些测试。 |
| 队列浏览器 | 既有 `session-message-queue.spec.ts --grep 'steer\|Steer\|steering' --workers=1` 6 passed，覆盖入口能力投影、暂不可用、空闲与未知结果；不等同原生 App 点击证明。 |
| TypeScript / 行数 | `node quality/typecheck.ts`：13 个项目、1021 个维护源码全部通过；`check-source-size.ts` 通过。 |
| OpenSpec / coverage | 本 Change `validate --strict --json`：valid=true、issues=[]；`quality/run-test-plan.ts coverage` 退出 0，仅证明 Current 绑定投影生成。新增 Proposed Scenario 已在本 Change coverage 中映射到实际测试。 |

真实协议所测入口 SHA-256：`7c858fe436027e36a9346b6f766ebab52301b094a15f6737c5c92fa738a3dbd7`。本地 npm 归档 SRI：`sha512-e/Nzta27w0OzjvroIG8P7npWSOFCnVzVYeqEa4BWRv6M6zfBXKIPFy7TyxSMP6C/L58WHbIAlWMwvnWdVoSg5A==`。

Host 测试首次因隔离工作区缺少运行资源中止；使用正式 `build-app-runtime.ts` 入口准备后，才暴露上述基线测试编译错误。该准备报告 `missingTexts=1`、`runtimeGaps=[]`，本次没有扩大到许可证补齐，也不声称发布门禁已通过。

该次源码提交按用户明确授权收束。当时尚未完成 Host steering 测试、完整 Core/Host Catalog、原生 App 点击、当前安装材料更新、正式目录支持证据发布及 Current 推广；没有推断 Ready、Human Accept、合并或发布。当时已安装的 `.1` 制品及缺失的支持记录不会因源码提交而变化；实际 App 生效需要更新 Host、安装新 Connector 并具备匹配实际 Host/客户端的支持证据。

## 后续实际修复与有限推广（2026-10-17）

用户随后授权合并、推广与实际修复，并明确授权处理阻断项目打开的历史 Accept 读取兼容。新 App 和 `.2` 已实际安装，使用 Codex App 自带 `codex-cli 0.163.0-alpha.10.2` 验证队列 Steer、同一 Turn 注入、后续普通发送及第二次启动；真实历史验收原文字节哈希保持不变。Steering 两项补充 Scenario 和旧验收读取 Scenario 已推广 Current，原生材料、本机目录发布、Catalog 保留失败及未验证范围见后续验证记录。Host 邻近测试编译缺口、完整兼容矩阵及公开发布继续独立保留。
