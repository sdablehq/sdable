# Agent 连接与设置实施顺序

连接基础层使用 Rust。优先整块复用依赖与许可适合的 Rust 实现，保留原生字段、测试和能力。Orca、T3 的 TypeScript 源码只用于核对行为与异常场景。Zed 的 Rust 代码逐模块检查依赖和许可。没有合适的独立模块时，先用对照用例验证已有 Rust 实现，按缺口移植。禁止引入上游 TypeScript 模块、Effect 或新的 Node 代理进程。既有前端只处理展示、草稿与交互，外部 Agent 自身的启动要求不变。

## Changes

1. [双向 RPC 消息按方向关联](../../openspec/changes/isolate-rust-agent-rpc/proposal.md)　将逐行写入和消息分类移入 agent-transport。Host 保留协议方言、错误脱敏和业务事件。 [任务](../../openspec/changes/isolate-rust-agent-rpc/tasks.md)

2. [自定义 Agent 的启动输入可以无损编辑](../../openspec/changes/preserve-custom-agent-launch-inputs/proposal.md)　沿用配置版本与 Rust 启动路径。修复已有设置表单对参数和环境的编解码，补充拒绝提交与子进程回归。 [任务](../../openspec/changes/preserve-custom-agent-launch-inputs/tasks.md)

3. [Agent 设置可追溯实际启动选择](../../openspec/changes/unify-agent-settings-and-launch-status/proposal.md)　在 Rust 端为设置详情与启动共用选择来源和失效条件，在现有设置外壳提供验证和修复入口。 [任务](../../openspec/changes/unify-agent-settings-and-launch-status/tasks.md)

4. [用途设置解释本次选择](../../openspec/changes/show-effective-agent-intent-settings/proposal.md)　复用 Core 资格判断，显示生效项、被跳过项及原因，提供回到具体连接的入口。 [任务](../../openspec/changes/show-effective-agent-intent-settings/tasks.md)

5. [跨连接的回执不得串入新请求](../../openspec/changes/reconcile-agent-delivery-after-reconnect/proposal.md)　对照上游断连及请求回收行为，验证并补齐 Rust 路由隔离和 Sdable 的结算边界。 [任务](../../openspec/changes/reconcile-agent-delivery-after-reconnect/tasks.md)

前两项可以独立验收。第三项贯通设置和运行，第四项基于同一选择事实展示用途，第五项可在第一项之后独立验证。各项完成度以任务列表为准。

## 归属与验收

- Rust 传输层拥有帧、方向、请求关联和连接关闭。Host 拥有进程、认证、发现、协议方言和诊断。保留已有的凭据写入、回读和脱敏路径，沿用[既有接入规格](../../openspec/changes/fix-agent-api-key-entry/proposal.md)。
- Sdable 拥有用途、默认顺序、权限、历史身份与工作结算。设置和真实派发消费同一份 Rust 解析结果，页面不得自行推定就绪。
- 入口沿用 Sdable 的设置外壳、控件、排版和双语文案。按[设置验收](agent-connection-sources.md#设置页验收场景)验证自定义和内置路径，区分浏览器模拟、Host 测试进程和真实 Agent。最终验收覆盖保存、发现、重启、实际发送、原会话恢复及故障修复。不要向实际工作重复派发。
