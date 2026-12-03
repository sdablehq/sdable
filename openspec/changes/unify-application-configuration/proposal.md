# 建立应用配置的统一解析与类型化注入契约

状态：Proposed，2026-10-07。本轮修订 Spec、架构设计和迁移验收计划；运行实现、原生验证、真实 Agent 与发布 CI 尚未执行。工作由外部开发工具承载，不声明 SDable 已自托管这些步骤，不推断 Definition 确认、Ready 或 Human Accept。

## Why

应用需要一个稳定的配置边界：配置来源可以按部署需要组织，消费模块只依赖自己需要的类型化配置；所有必需输入在启用消费者前完成解析和校验，生效时机与可变范围明确，失败能定位到配置来源。新增来源、调整部署参数或更换装配入口时，不应要求各模块重复实现读取、优先级、默认值和错误处理。

当前各模块分别读取文件、环境变量或固定默认值，缺少上述共同契约。Tilt 下载前才发现缺少 Catalog 是这一缺口的一个迁移案例；本 Change 的目标是建立可持续使用的配置能力，使同类缺项在统一配置边界被发现。具体现场、消费者和旧入口见 [迁移清单](migration.md)。

## What Changes

- 按领域定义应用配置的类型、允许值、默认值、消费者与生效周期，保留用户可变设置、协议不变量和业务事实的既有权威。
- 将输入读取、确定性合并、结构及语义校验、消费者装配分开；配置不合法时不启用依赖它的消费者，错误保留来源且不泄漏秘密。
- 在装配边界把已校验的只读配置分组注入消费者。模块不接触配置源，不持有整份配置服务，不维护另一套默认值或来源优先级。
- 采用成熟的分层 Configuration 与类型化 Options 模式；在现有 TypeScript 构建入口和 Rust Host 初始化中实现最小闭环，不引入新的 DI 容器或运行控制面。方案比较见 [设计](design.md)。
- 明确 SDable 的首版部署策略：最外层缺省 test、显式 production、仅 test 可本机覆盖、构建固化、运行时只读；这些是本产品的取舍，不冒充成熟框架的通用规则。
- 首批迁移 Tilt、Web/Tauri Preview、App updater、Managed Connector 和清单生产者，退出各自旧读取入口；本机材料准备及正式发布分别由交付验收能力负责。

## Capabilities

### New Capabilities

- `application-configuration`：拥有领域配置契约、解析与装配分离、窄类型注入、可定位诊断，以及 SDable 的环境选择、合并、生效和构建缓存规则。配置服务的类名与具体框架不构成行为权威。

### Modified Capabilities

- `managed-component-delivery`：完整修改「Preview Bundle 本地测试来源」与「来源种类显式声明且不静默回退」，保留既有 Scenario；将来源输入迁移到应用配置，继续由交付 owner 验证实际材料。
- `app-update`：完整修改「App 更新由 Host 下载并验证」，保留下载成功与失败 Scenario，接收类型化配置及显式禁用状态；安装门禁不变。
- `agent-connection`：注入统一 npm 目录包、stable 标签、Registry 与检查间隔；删除用户来源覆盖和来源记忆选择，候选、自动检查与安装生命周期仍由 Connector owner 承担。
- `application-settings`：只读投影环境与有效来源，不增加运行时切换或配置编辑入口。
- `release-verification`：负责显式本机材料准备、生产 CI 固定配置、分层证据和上传回读后再更新索引。

## Impact

- [设计](design.md) 说明成熟方案、责任边界与适配；[迁移清单](migration.md) 记录当前消费者、首批字段、替换次序与旧入口；[coverage](coverage.md) 逐 Scenario 规定证据；[tasks](tasks.md) 安排依赖顺序。
- 预计实现范围为 `config/`、`tooling/build`、产品构建/打包入口、Desktop Host 初始化与对应消费者、平台配置生成、Settings 和发布 CI。本轮不修改运行实现。
- 延续已协调的 [受管交付设计](../deliver-managed-components/design.md) 与 [Connector delta](../bind-codex-connector-to-sdable-release/specs/agent-connection/spec.md)；相关来源规则共同验收后再收口。
- 保持现有下载默认时限、验签与完整性规则、Human 显式安装、历史记录和持久格式。连接器的自动检查与六小时默认间隔由关联 Connector delta 拥有，配置层只提供输入。不执行换钥、数据迁移或自动安装，不为未来来源预建通用插件框架。
- Current 未推广；Spec 检查与文档 commit 只证明设计材料的收束。实际证据边界见 [验证记录](verification.md)。
