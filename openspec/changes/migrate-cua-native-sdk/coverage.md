# Scenario coverage

本次建立 delta，Current 暂不推广。修改的完整 Requirement 保留 Current 的全部 9 个 Scenario；新增分发 Requirement 含 2 个 Scenario。命令、结果和未执行范围见 [verification.md](verification.md)。

| Scenario | 验证路径 | 本次结果与边界 |
| --- | --- | --- |
| 原生输入使用唯一新驱动 | `cua-sdk.test.ts`、`native-capabilities.test.ts`、`preview-window-identity.test.ts`、旧入口检索 | SDK 接线、参数/结果保留与旧入口拒绝通过；真实窗口输入待验收 |
| Cua 运行失败后释放并重新观察 | `native-channel-lifecycle.test.ts`、`cua-sdk.test.ts`、Host `native_preview::` | 真实 SDK/daemon 断连、无重放、新连接恢复及 Host 既有清理测试通过 |
| Cua 前台动作归还焦点 | `native-capabilities.test.ts`、`tauri-preview-window-management.test.ts` | 原始输入参数与 presentation 夹具通过；真实 Cua 焦点归还待验收 |
| 未确认动作通过新观察判断效果 | `native-capabilities.test.ts`、SDK raw result 夹具 | 完整 effect/扩展字段保留、无附加截图和无重放通过；真实 Agent 判断待验收 |
| Agent 工具与实际驱动能力一致 | 固定 0.28.2、原有工具 catalog 契约、类型生成检查 | 版本、schema 与旧别名拒绝通过；真实 Agent 路径待验收 |
| 快捷键指向已观察的输入位置 | `native-capabilities.test.ts` | 原生坐标及参数无损透传通过；实际按键投递待验收 |
| 嵌套原生对话框保持实例归属 | `preview-window-identity.test.ts` | 最内层对话框、歧义拒绝及实例归属夹具通过；真实嵌套对话框待验收 |
| 原生控制连接保留驱动会话 | 真实 SDK/daemon 生命周期测试、`cua-sdk.test.ts` | 同连接连续调用、空闲活性、关闭后拒绝、取消先于清理通过；AX 引用连续输入待验收 |
| 原生观察保留静态结果文本 | `preview-window-identity.test.ts`、SDK raw result 夹具 | 静态 AX 文本与完整结果字段保留通过；真实窗口观察待验收 |
| 独立分发使用同版本原生 SDK | `stage-cua-sdk.test.ts`、实际 `stage-preview-tauri.ts` | 独立普通 node_modules 布局、FFI 加载、版本一致及原生签名通过 |
| SDK 缺失或不兼容时拒绝接入 | SDK staging、adapter endpoint 与真实缺失 endpoint 测试 | 缺依赖、版本不符、不支持的平台、外来 Host 身份及缺失 endpoint 均拒绝，不回退 |

复用 Current：原生工具无损执行、越界与旧入口拒绝、策略生命周期绑定控制连接，以及原生对话框观察与输入保持受管归属。Host NativeSessions 与 indicator 的既有验证保留。源码、夹具、真实 SDK/CLI daemon 和签名 Host/真实 Agent 是不同证据层。
