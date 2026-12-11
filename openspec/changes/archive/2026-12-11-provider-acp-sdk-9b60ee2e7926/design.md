## 依赖与职责
页面通过 Composer 调用 Host 的业务动作。Core 拥有会话、Turn、输入身份和结算。Host 依据已选 Provider 实例的注册项取得适配器，准备并持有执行绑定，将准备、发送、同轮追加、回应、停止、读取历史与释放交给原绑定。适配器把操作、事实及诊断在执行契约与原生运行时之间翻译。
## 两种路径
ACP 注册项建立协议连接并完成标准协商；SDK 注册项通过对应适配器创建客户端并持有会话或 run 句柄。配置查询按原生能力可先于或晚于原生会话创建；Host 按草稿、一次性查询、正式会话管理资源。每个绑定按实际声明和当前执行报告适用能力。
## 失败与恢复
请求始终关联原绑定、原会话与原执行。旧连接事件与迟到结果只归原操作。应用退出释放各作用域持有的资源；中断后按该路径的能力恢复原会话或报告未知，保留原输入的投递事实。
## 存量 Spec
将 provider-protocol 两项 ACP 唯一入口要求分别收窄为 ACP 握手与正式执行路径；沿用原场景。turn-admission 的一次逻辑提交和 turn-settlement 的取消期限覆盖两种路径。复用前置修复形成的结果端口和依赖规则。
## 页面与运行时的分界
页面调用 useComposer 的业务动作（如 selectModel）→ Host 按草稿、Settings 查询或正式会话找到 owner → 已登记的 Provider 适配器 → ACP 连接或 SDK 客户端 → Agent。Core 负责接纳和结算，ACP 负责协议交换。收到目录、实际可选配置、配置生效、会话可发送分别取本次操作的结果。验收两种顺序：模型随创建传入；准备会话后才取得配置。快速改选时迟到结果归原选择，首发后旧草稿的清理不能释放正式会话。页面只消费结果，无需选择 beforeNew/afterNew。
## 可复用的上游做法
- [T3 实例注册与查找](https://github.com/pingdotgg/t3code/blob/ff240852570a9f66ca3ca5b1388b743fc345411a/apps/server/src/orchestration-v2/ProviderAdapterRegistry.ts)、[会话与 Turn 操作接口](https://github.com/pingdotgg/t3code/blob/ff240852570a9f66ca3ca5b1388b743fc345411a/packages/provider-core/src/server/ProviderAdapter.ts)。照用按实例取得实现、按原线程和原执行派发的关系。具体路径由接入方选定；Codex、Claude、OpenCode 沿用现有 ACP，Cursor 验证本地 SDK。单个 Provider 无需同时支持两条路径。
- [Zed 连接接口](https://github.com/zed-industries/zed/blob/main/crates/acp_thread/src/connection.rs)区分配置读取、有效值与关闭能力；对应 Sdable 的配置结果与资源 owner。[Tutti 适配器工厂](https://github.com/tutti-os/tutti/blob/207beeea554435618dffd3b579d0ffe112b065c4/packages/agent/daemon/runtime/provider_descriptors.go)和[消息读取](https://github.com/tutti-os/tutti/blob/207beeea554435618dffd3b579d0ffe112b065c4/packages/agent/store-sqlite/activity_message_read.go)可参照注册边界；Sdable 按 Agent 原生历史冷读，Core 只持有既有业务身份和结算事实。
- 输入发出、Agent 接纳、Sdable 认定原 Turn 消费是三个可区分的事实。它们可以同时成立，也可能只有前两项可知。沿用既有认领与结果接口，由适配器解释证据；不向所有 Provider 要求 LLM 回执。Turn 结束后由外部源自动续轮属于后续独立能力，届时先定义公共触发与去重，再适配各家通知（例如 Claude 的 task_notification）。