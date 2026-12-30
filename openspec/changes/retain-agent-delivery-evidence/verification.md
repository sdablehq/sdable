# 节点 12 投递与轮次控制

本轮工作树以 5b16a3fe0253f18571292ffc3ab526599ceb480f 加已有 06 等未提交输入为起点。记录在本机忽略目录 `.test-results/parity12/`，校验值仅核对本机副本。未提交或推送。参考仅查阅固定版本源码，未实跑 Orca。

## 施工顺序

1. 独立范围审查者 scope12 先清点，再核对 D1–D5，通过后冻结。来源见 [设计](design.md) 和 source/blobs.json。start.status、start.json、start/ 记录起点。freeze.md SHA-256 前缀为 beee1c9deaed，另见 freeze.sha256。
2. 2026-12-30 UTC 07:19 冻结。首轮 baseline.log 201 通过、5 失败、4 忽略。D1 夹具改在 Controller 注册后认领，D4 非真实输入组合按用户 CUT 排除。baseline2.log 202 通过、4 失败、4 忽略。07:26 留 gate.log 和 Change。三处失败来自要求指定新增字段的临时断言，仅证明字段不存在，未证明用户行为失败。
3. 用户补充的 CUT 与测试取舍经 scope12 复核。保留原探针和失败，按原始行为而非给定字段补测，见 revise.log、baseline3.json、baseline3.log 和 gate3.log。07:31 放行。本次两项整批改动被自动审批拒绝，一项拟改 Core 等层保存字段，一项拟给多条运行路径加诊断。两项均未执行。按实际风险缩小至等待写锁时的 Stop 修复。未把诊断轮转或历史记录缺项视为已补齐。
4. 仅对 SDK 合同驱动取得写锁后复用 Dispatch::write，沿原 Admission 与 Stop 放行或退出。未改 Core、协议或结算。原有“打开时停止”用例覆盖不了先通过取消检测、再等待写锁时被停止的误发。同样强化现有 ACP 用例，让 session/new 实际阻塞，确认停止后才返回成功。五组额外冷读对照仅属本次取证。

## 受控基线和复跑

在已准备的桌面测试构建环境，使用现有应用构建上下文运行 `cargo test -p sdable-desktop --lib`，筛选 steering、acp_host 的 timeout_tests 与 turn_supplement_tests、sdk_contract、cursor_sdk、agent_turn_registration_tests、first_message、session_message_queue、supervisor::driver、acp_transport::readers、notifications 和 session_workspace。精确参数见 test.sh 与 cargo.sh。Core 用 `cargo test -p sdable-core --lib -- message_queue:: turn_command:: message_steering:: lifecycle::`。ACP 用 `node quality/node_modules/vitest/vitest.mjs run --config quality/vitest.config.ts --maxWorkers=2 sidecars/acp`。控制对端是 Node 子进程或内存 SDK 合同，不计入真实厂商执行。

- B3 实测 205 通过、1 失败、4 忽略。D2 锁住 SDK 写入、启动 Turn、在释放写锁前停止，改前仍写 1 次并进入派发后取消超时。ACP 打开时停止 0 写，准备中与写前停止重启后不补发，显式恢复只取第二项。
- D1/D3 临时扩展在原有 receipts 用例中先以同一 turn:input 入队并认领。Cursor 桥收到一次 send 后明确 notSent、ACP 明确拒绝均保留 Failed 与各自诊断。两者断线未取得回执时均为 Unknown，没有原生 Turn。Cursor 确认 accepted-1 后断连仍为 Unknown，冷读保留该原生标识。五项只出现一个原输入与一个 Turn。各自请求和诊断见 baseline3.log 第 162–176 行。单凭冷读队列的 dispatched 不能证明接收，也不能独立区分未发与拒绝。等待超时的原连接 reference 核对、换连接隔离、重复结果排斥另用 cursor_sdk::receipts 和 bridge_tests 复跑。
- D4 复用 Steering 原消费边界、迟到、连续输入、换代与暂停恢复用例。D5 邻接 Core 56 通过，ACP Vitest 8 文件 56 通过，见 core-start.log、acp.log。两者实现无变化。

## 受控复验

候选产品配合临时取证夹具，candidate.log 共 206 通过、0 失败、4 个显式真实环境用例忽略。第 20、119 行打开时停止与锁等待均为 0 写。第 165、171、178、212、240 行五组均为一次请求、原身份与预期终态。第 396–397 行两种停止的重启和恢复通过。未复用历史跑数。临时夹具的已测试源码见 extended/，只移除本轮新增的 Steering 诊断扩展后固定 CR 候选。

## 统一独审和正式复验

T4 两位无历史独立审查者均通过，无阻断，集中返工 0 批。两人对照 cr.json，SHA-256 为 a6054385aa3288b6b02ce305a441d4a7101924d6c9a6787c7c96ab6ef9ff6939。范围审查者 scope12 对照起点、完整差异、参考、冻结与调整理由，认可复用既有证据并仅保留两种停止时序覆盖。正确性审查者 correct12 独立复跑 49 通过，0 忽略，见 correct12-cr-a6054385.log 第 1–5、16、29 行及末尾。两份审查范围与边界见 cr-review.md。审查通过不代表冷读可恢复全部投递事实。

正式版本 permanent.log 第 20、119 行和末尾为两类零写，206 通过、0 失败、4 个需特定认证或厂商场景的显式忽略、2656 未选。未将重复复跑相加。依赖边界、相关 Rust 格式和 typecheck 通过。源码大小初次入口不存在，改用 quality/config/source-size-inspection.ts 现有检查，size-check.log 报告本次差异以外的超长与 include，未计全仓通过。桌面构建在 gen/schemas 生成的 3 份 WebDriver 测试声明核实仅有本次权限增量后清除，未动起点改动。

## T5 一次实机主线

2026-12-30 07:40–07:45 UTC，macOS，Sdable 0.2.5，测试构建执行 cargo build -p sdable-desktop --bin sdable-desktop --features desktop-automation。desktop.log 与应用副本 SHA-256 均为 fc45ad361be58801f45d5e5bb42899f7defe1532515ff07c505575def6b30502。空白项目 P12RepairVerification，独立配置 com.sdable.desktop.parity12ui1230。只复制受管连接器程序与版本文件，使用本机现有认证。WebDriver 驱动离屏桌面设置、输入、发送和停止。原生直接调用仅用于隔离项目准备、窗口和只读核对。合成输入禁止工具和文件访问，只要求回显唯一标记，追加和停止用数字序列留出运行时间。复验用全新标记，发送前查队列，同一标记不重发。

下列行号均指 observations.jsonl，标识只记末八位。实际进程见 processes.jsonl，核对结果见 real-verification.log。

- 第 1–38 行。设置页刷新 Node，首次未出现认证控件，确认空队列后再次检测 CLI 并刷新状态。Node 26.0.0，Claude Code 2.1.329，受管 ACP 0.106.0，账户 ready，模型 6 个。选择默认 haiku、标准速度、请求批准。界面显示 deepseek-v4.1-flash[1M] (haiku)，未验证云端实际模型。每次点击前确认输入框为 requestApproval。
- 第 39–43 行。首条 P12A5KF 成功，本地会话 ae32b384，原生会话 b99bc866，轮次 80375b18。页面回到项目列表后重开该会话，未重复发送。
- 第 56–64 行。P12STEER5KF 运行时确认支持追加，再点击 P12PLUS5KF 一次。原轮 2a153c16 的回答包含两个标记，新增输入 42861548 在界面和记录各一次，边界偏移 [616, 550]，没有新增执行轮。
- 第 72–78 行。P12STOP5KF 的 7350d9e5 运行时点击停止，记录 interrupted，4 项输入、3 轮，队列暂停，应用正常退出。
- 第 79–84 行。同一应用重启，在打开会话前禁用历史恢复读取两次。与第 77 行相比只有连接状态变成断开，历史、原生身份、队列、终态和追加位置均未变，无自动补发。
- 第 85–99 行。主动重开旧会话，发送 P12NEXT5KF，原生会话不变，ba0e6b79 收到可见回复，原 7 条消息未变，暂停解除。全程 5 次独立发送点击、4 个执行轮，3 个完成、1 个中断。两次应用退出码 0，均无观察到的残留子进程。未捕获厂商原始网络写出或计费。该项只计 Claude Code，未实跑其他厂商。

## 裁决

D2、D3、D4 和 D5 按所列边界通过。D1 中未确认断线不报成功，原生接收后断线保留身份，驱动当轮区分未发和拒绝。**D1 冷读独立核实明确未发未通过**。candidate.log 第 164–165 行的原输入经 Cursor 桥明确返回 notSent，落下的错误只有 invalid input。第 170–171 行 ACP 拒绝保存了具体错误。两个终态都为 Failed，队列均为 Dispatched。不能依错误文案倒推前者未调用 Agent。第 212、240 行的断线可从原生身份区分是否已有确认。日志中的 expected 是输入标签。该结论按行为判定，不要求特定字段，也未将旧探针失败改为通过。两项较宽方案未获自动审批，不拆分绕过。此次不宣称全部持久回执已对齐。

本域施工和独审共 3 个上下文。相对起点，产品 Rust +12/−16，永久测试 +53/−5，新增 1 例并强化 1 例。D4 普通 Composer 明确未消费回到 FIFO 适用原合同，失效的精确追加不改投。Orca 只读源码，历史 06 只复用设施，未计入本次通过。用量由外层计算。
