## 一次选择涉及三个事实

用户选了 M，表示草稿保存了一个意图。目录里能读到 M，表示该作用域能展示它。只有正式会话确认 M 生效，Host 才有本轮按 M 派发的依据。配置可以只读，已读值与可修改范围应分别交给页面。切换到 N 后，即使 M 的参数最后返回，也只更新仍适用的 M 目录。

## 草稿与正式会话的交接

草稿创建、页面挂载与首条输入准入各有独立时机。需要先建原生会话的适配器可以为草稿准备绑定。Core 接纳首条输入后，Host 将该绑定交给正式 Session。旧页面随后卸载，只能结清原草稿仍持有的占用。关闭能力由 Provider 声明，关闭权取决于 Host 记录的当前所有者。

## 页面消费的业务接口
AgentModelSelection 显示模型、档位和加载状态。Composer 通过 useComposer.openModelMenu / selectModel / send / abandonDraft 表达用户动作，选择继续保存在 composerIdentity 对应的既有工作区草稿。Settings 调同一发现端口，将最终选择写入 Agent 意图。打开菜单只读目录；选定模型才读参数。单次选择只发出一次业务意图。
## Host 与适配器端口
| 操作 | 输入与输出 | 所有权 |
|---|---|---|
| listModels(scope) | 所选接入、有效认证和连接配置、草稿或一次性查询作用域 → 该来源实际可见的目录 | Host 复用有效目录、管理查询代次；适配器决定从已有目录、活动连接还是临时会话读取。 |
| modelParameters(scope, modelId) | 目标模型 → 已声明且可用的档位，或原始诊断 | 切换 M 到 N 时，M 的迟到结果只能更新仍适用的 M 目录。请求尚未完成与上游未声明某维度在投影上保持区别。 |
| open / prompt | 首次准入的原输入、工作区、可能已准备的绑定、当前 Turn 快照 → 原生绑定与执行结果 | Host 将同一草稿取得的资源交给正式 Session。适配器在实际发送前确认所需配置；热发送取新的 Turn 快照。 |
| release / close | 作用域或原连接 → 释放结果和保留归属 | Host 结算持有或借用。Settings 查询结束回收其资源；草稿改选复用仍适用的绑定，放弃、切接入、关闭项目或退出由 Host 回收。 |
## 现有入口与责任归属
ProjectEntryChatContent 中 chooseModel、draftModelPreparations 和 reservation 回收逻辑分别迁到页面动作与 Host 资源 owner。AssistantThread 复用原草稿存储；AgentIntentsPanel 保留保存偏好的职责。前端传可识别的业务作用域，原生 reservation 和创建时序停在 Host/适配器内。
SessionController::discover_provider_models_with_budget 已通过 ProviderModelDiscovery 分派。将 discover_provider_model_parameters_with_budget 中按 Cursor 分支调用的逻辑纳入同一 Provider 边界。保留现有目录预算、实际身份、配置版本和失败工厂；参数查询进入所属实现。acp_catalog 中的私有方法与配置解释迁入相应适配器。装配处选择实现一次。
## 一次首发与失败
Core 接纳首条输入后生成正式 Session 与 Turn；Host 交接草稿资源并构造本轮执行上下文。正式配置被拒或仅应用部分时，返回未派发和可重试原输入。prompt 可能写出后断连时，按原输入及原 Turn 保留已发布正文和未知结果。借用连接只释放本次占用，主错误与释放失败按已有错误链投影。
## 端到端依据
核心 Spec 是行为依据。docs/refactor/agent-provider-context-map.md 提供调用方向与现有入口。公共发现、结算和生命周期的状态只由上述所属方写入。
