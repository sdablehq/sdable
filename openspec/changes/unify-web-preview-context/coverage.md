# Scenario coverage

本表记录 Proposed 场景的实际验证层级。Current 的 98 个 Preview Scenario 仍沿用既有 Catalog 映射；映射完整不代表本次全部执行或通过。完整命令、报告与限制见 [verification.md](verification.md)。

| Proposed 场景 | 实际验证入口及证据 | 尚未证明的部分 |
| --- | --- | --- |
| 共享现场连续传递；Human 捕获 Preview | `quality/checks/check-preview-browser.ts`：实际 Chromium 的输入、存储、滚动和同 Page viewport PNG；`web_preview_live_tests.rs::codex_acp_web_preview_keeps_one_page_across_human_and_agent_turns`：真实 Codex ACP 两轮与 Human 交替追加，独立回读完整值和 Capture PageId | 原生 App 的生产 IPC、画面、Human Capture admission 与真实 Provider 组合验收尚未执行；不把测试代为 Human Accept |
| Capture 期间目标失效 | worker 对已有 Page、导航代次、页面身份和 viewport 检查；真实 Chromium 检查关闭最后一页后 Capture 拒绝；既有 Host basis/lease admission 契约继续执行 | 原生 Host 下采集途中切换/崩溃的端到端注入未执行 |
| 同地址标签页与弹窗保持当前目标一致 | 实际 MCP `browser_tabs` 创建同 URL 不同 Page、旧目标拒绝、回到原 Page 状态保留；同一检查补充实际 `window.open` 和当前弹窗关闭后的画面/Capture 目标 | 以检查实际结果为准；不使用 URL 猜测证明身份 |
| Human 浏览器交互映射到当前页面 | worker Chromium 证明 mouse、drag selection、wheel、中文文本、copy/cut/paste 事件；邻近 `displayPoint.test.ts` 证明缩放坐标；`preview-lifecycle.spec.ts` 证明输入权、失焦释放、旧排队输入和迟到成功/失败结果失效 | 系统中文输入法候选窗、App 系统剪贴板和实际设备交互尚未验收；合成 composition/文本不是物理 IME 证据 |
| Human 输入不能绕过控制权 | `control_plane/preview/web_control/tests.rs` 覆盖有效 viewer、Agent 占用、takeover pending、旧租约拒绝；命令在实例操作门内检查 viewer；UI fixture 证明只投影占用状态 | 原生命令+真实 Agent 同时输入的端到端竞态未执行 |
| Human 接管实际占用的 Web Preview | `session_controller/preview_takeover/tests.rs` 四项契约覆盖精确 Turn、父子/同级不受影响、持久 terminal 与 live 退出同时满足、错身份拒绝、迟到取消不影响后续 Turn；`web_control/tests.rs` 证明仅 lease Drop 不交还控制权、pending 可重试 | 15 秒超时的原生 UI 全链路与真实 Provider 在途操作组合未执行 |
| 后续 Turn 从 Human 修改后的页面继续 | 真实 Codex ACP 测试两轮共享 Provider Session 与 Page，第二轮重新观察 Human 追加内容；最终值由独立 worker 读取校验 | 该 live 测试使用真实 AcpHost 和 worker，未覆盖正式 App 的 Preview 工具租约包装 |
| 展示重连保留现场；慢速/断开的画面消费者 | Rust `display_frames_are_bounded_and_do_not_block_an_in_flight_agent_response`；UI fixture 的同组件展开/页签、显式重连、新租约、旧输入代次拒绝；实际 Chromium 最新 JPEG 帧 | 原生 App 持续显示时的延迟、CPU 和内存体验未测量 |
| Web 画面订阅随可见性启停 | `preview-lifecycle.spec.ts` 验证三种切换、旧订阅迟到投递、恢复最新观察和零旧 IPC 请求。Rust `display_frames_are_bounded_and_do_not_block_an_in_flight_agent_response` 验证逐帧确认、最新观察合并及结束订阅。隔离原生 App 的详情页签、截图页签和讨论栏实测每次关闭通道后 850 ms 收到零帧，恢复同一 `PageId`、同一 DOM 实例和未提交输入 | 讨论使用真实讨论栏入口与离线建立的会话。原生断线重连与在途消息竞态以 Rust 和浏览器 fixture 验证 |
| 共享浏览器故障明确丢失现场 | Rust transport failure、退出期间 Child 保留、旧无版本协议拒绝，命令与 display 保留同一错误；实际 Chromium 最后一页关闭后不隐式创建，显式 view 恢复 | 原生 App 下 renderer crash/worker crash 的交互验收未执行 |
| Preview 启停沿用运行边界；跨 Attempt 隔离 | 实际 Chromium 两 worker 的独立存储、停止与干净重启；既有 Host 退出契约；UI fixture 保持原 Preview start/stop；旧第三上下文产品入口零残留 | 原生 Preview Service stop 与真实 Agent 占用的完整回收未执行 |

新增 Rust 邻近测试由语言原生模块发现；真实 Provider 用例显式 `#[ignore]`，本次另行使用 `--ignored --exact` 实际执行。fixture 与真实 Chromium/Provider 的证据分别记录，不相互替代。
