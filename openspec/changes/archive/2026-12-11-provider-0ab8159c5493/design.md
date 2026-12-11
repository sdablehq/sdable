## 归属与调用
逐段核对公共能力协商、操作结果、Host 结算、sidecar 事件及其依赖。协议编解码留在 ACP；hook 资格、原生标识、屏障、放行和迟到回执解释放回所属 Provider。公共端口接受原认领的投递结果与可回放位置，反馈该次持久结算；需要等待此结果的适配器持有并释放自己的原生等待对象。保留主错误及收尾次生诊断。
## 机械约束
按 Rust 模块与 TypeScript 模块的 owner 检查生产依赖图。装配入口选择适配器，公共层只依赖契约。拒绝直接、经重导出或公共 helper 间接引用另一家私有实现；按目录或包归属识别新 Provider。合法的标准协议与基础设施仍可复用。
## 存量契约
细化 provider-protocol 已有「Provider 能力矩阵显式化且方言解析归属 Provider」。沿用既有同形回执、未知结果、首条指令与回放场景。deliver-steering-at-native-boundaries 所述原生顺序分别由 Codex 与 Claude 兑现。
## 从现有路径判定归属
| 场景 | Worker 应保留的执行语义 |
|---|---|
| 首段 assistant 输出仍在流式生成 | 受管 Codex 等 PostModelRequest 再引导；Claude 依本家 Stop/PostToolBatch 与输入 hook 交付。原生 Agent 可更早接受引导；Sdable 的正式气泡还需要冷读能恢复其前一段输出。验收首段尚未持久时的追加、停止和重开。具体时序见仓内 openspec/changes/deliver-steering-at-native-boundaries/{proposal,design}.md。 |
| 多家采用同一种私有机制 | 逐项查看协商、输入、回调、错误及回放。即便三家同形，原生关联与收尾仍由各家独立实现。标准 ACP 编解码、公共业务身份与持久结算各有自己的 owner。 |
| 以另一家接入反查 common | 对照 [T3 Antigravity 边界](https://github.com/pingdotgg/t3code/blob/ff240852570a9f66ca3ca5b1388b743fc345411a/apps/server/src/provider/acp/AntigravityProtocol.ts#L1298-L1330)。它利用待处理追加与回复结束事件划界。用此例检查公共端口能否接收不同证据；只迁移误入公共层的私有条件。以后出现新的业务结果，可另修公共 Spec。 |