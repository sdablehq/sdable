# 设计：Preview 与 Tilt 资产交付

## 目标

只提炼当前 Web Preview、Tauri Preview 与 Tilt 实际共用的下载、验证与安装能力；缺失时在所属上下文呈现可恢复状态。Tilt 独立分发以减少 App 体积并复用资产，不与 Connector 的客户端兼容发布合并成新框架。

## 边界

**共同交付（本能力所有）**：当前三个消费者的交付身份、用途分组、来源选择、完整性与签名、下载解包、安装/升级原子发布、版本目录、状态投影和引用保护。Preview 卸载提交后清理继续遵循 `guard-preview-bundle-uninstall`，不能把安装失败回滚套用到已提交卸载。

**Preview 域保留**：protocolVersion 兼容、每个 Runtime 的必需文件清单与 entry、`web_capture_dir` 之类专属路径、capability 声明（例如 expand）。

**Tilt 域保留**：Tiltfile 语义、owner 回执身份、孤儿恢复、"非本 Host 所有权即失败关闭且不自动重放"。Current workspace-runtime 的“缺少 Tilt 明确失败”由本 Change 的完整 MODIFIED Requirement 明确改为可恢复未就绪；与 owner 初始化 Change 同步该共享条款，原代际行为不变。

**Service 域保留**：服务目标的定义、依赖与组件引用（`ProjectServiceDefinition` 及其 `bundle`）。

## 决定

### 1. 提炼既有注册表，不新建机制

`PreviewBundleRegistry` 已有签名、下载、验证与原子发布。复用其中真正共同的操作，并为 Tilt 提供领域验证；Preview 的身份类型、协议及材料校验继续由 Preview owner 承担。

来源清单声明已支持身份的版本、入口与交付材料，Host 领域适配器确认其支持范围；仅新增清单条目不能让未知组件获得运行能力。无需为本次三个消费者创建任意组件扩展协议，也不把删除封闭枚举作为验收目标。

### 2. protocolVersion 变为可选

Preview 用它表达协议兼容；Tilt 不需要。保留字段但不强制所有组件声明。

### 3. 依赖模型保留并区分层次

现有 `PreviewBundleRequirement` 形状可直接复用：区分通用前置（如 Node）与组件专属条件（`capture-browser`、`xcode`、Tilt 自身条件）。

### 4. 缺失即状态，复用已有先例

`service_configuration.rs` 已经在组件不可用时返回 `{"availability":"unavailable"}` 而不是错误；Current `managed-component-delivery` 也已经规定"所需 Preview Bundle 尚未安装时 Preview 保持不可用并呈现安装入口，且不在执行路径静默下载"。

本能力把这条既有语义从 Preview 泛化到全部受管组件，并补齐三种可区分状态：未安装、有可用更新、依赖未满足。

### 5. 来源种类显式声明

2026-10-07 来源配置协同：来源选择的拟议替换由 [统一应用配置 Change](../unify-application-configuration/proposal.md) 拥有。构建入口默认 test、显式 production，统一解析后固化并注入；状态继续标明实际来源，production 映射既有 release，失败不静默回退。本 Change 不再提出“启动环境 → 编译环境 → 登记默认值”作为目标优先级，也不保留模块级来源环境变量入口。

仓库中不提交个人绝对路径；测试路径只在统一 test profile 及忽略的 test.local 中配置。对应 Current 来源 Requirement 的完整修改、嵌套命令、缓存与来源失败验收在上述 Change 中维护。本段为 Proposed 协同，不宣称旧运行实现已经替换，也不改变本 Change 的安装、占用或恢复职责。

### 6. 卸载引用保护泛化

现在"被未结算 Service 引用则拒绝卸载"是 Preview 专属逻辑。任何被未结算执行引用的组件都应受同样保护。

### 7. 迁移即删除

替换 Tilt 内置交付时，先删除 `managed_tools::tilt()` 的 App 资源路径及其回退入口，再接入受管资产；同一批验证完成前不宣称迁移完成。共同交付操作只保留一份有效实现，Preview 专属运行类型与协议继续存在。不保留内置与下载的双轨执行。

### 7.1 固定上游资产复用

Tilt 使用已验证的上游版本、平台/架构、来源与实际摘要。沿用现有固定 distribution 和 notices 来源，不编造 SDable 自产版本。来源条目继续满足本 Change 的签名、大小和摘要验证；选用上游原始资产或内容不变的镜像，不因独立下载而降低验证。

同一资产在多个 App 发布间使用相同不可变地址和摘要引用，避免重复上传。App 仍声明其支持的 Tilt 范围；仅 App 版本变化不会重新安装相同已验证资产。若需要改变实际资产，必须重新验证并提供准确的新材料身份，不能覆盖旧地址下的字节。

来源不可读、签名/摘要或平台不符、安装中断均保持原已提交安装。首次缺失只提示 Human 显式安装；成功后由 Human 显式重试原 Service 请求，不自动开始之前失败的执行。上游版本变化与 App 发版是不同事实。

### 8. 组件按用途分组

受管组件按用途分为两组：**基础组**与**预览组**。

基础组恰好声明一个组件（当前为 Tilt），且被同一执行范围内的全部服务目标共享；预览组为每个预览能力声明一项（当前为 web 与 tauri）。分组是交付与呈现属性，不改变 Preview 协议、也不改变 Tilt 的执行语义。

分组的消费者有两个：Settings 的下载区域按组归属呈现，启动要求解析按组区分"所有服务目标共享的要求"与"服务目标专属的要求"。

### 9. 启动要求分两层，组件状态只在启动时解析

**这里不新建领域实体，也不新造名词。** 代码与既有 delta 里服务目标已经存在，术语统一为**服务目标**：

| 概念 | 既有模型 | 既有 delta |
| --- | --- | --- |
| 服务目标 | `ProjectServiceDefinition`（项目声明的服务） | `unify-preview-lifecycle` 的"服务目标" |
| Change 的目标选择 | `ChangeRuntimeSelection.selected_service_ids` | 同上 |
| 冻结的目标集合 | `AttemptRuntimeBasis.effective_services` | 同上 |
| 服务目标声明的组件引用 | `ProjectServiceConfiguration.bundle: ServiceBundleReference{id, version, digest}` | 既有领域字段 |

因此本 change 只新增两层解析与职责分离，不新增实体：

```
启动要求 = 基础层（所有服务目标共享，与基础组组件 1:1）
         + 服务目标层（每个服务目标声明的组件引用，与受管组件 N:M）
```

**基数**（与现有实现一致，不是新设计）：

| 关系 | 基数 | 依据 |
| --- | --- | --- |
| 基础层要求 ↔ 基础组组件 | 1:1 | 基础组恰好一个组件 |
| 基础组组件 ↔ 服务目标 | 1:N | `workspace_tilt::key()` 以 `attempt_id` 为键，`RunSpec.services` 为数组：一个 Tilt 服务一个 Attempt 内的多个服务目标 |
| 服务目标 ↔ 受管组件 | N:M | 服务目标声明自己的 `bundle` 引用，再叠加共享的基础组组件 |

**职责分离**是这条决定的核心：

- Change 的启动区域只回答两个问题：**有没有服务目标**、**服务目标与组件的关联是否完整**。它 SHALL NOT 呈现基础组件的名称或安装状态。
- 服务目标存在性复用 `unify-preview-lifecycle` 既有的目标存在性投影，本 change 只补"关联完整性"，不另立判定。
- 组件是否已安装只在**实际启动**时解析；缺失时进入可恢复状态并给出该组件的安装入口（与决定 4 一致）。

这样 Change 区域不会因为 Tilt 未安装而报错，Tilt 也永远不会成为 Change 层的概念——它只出现在 Settings 的下载区域，以及真正需要启动基础组件的那一次提示里。

## 风险与对策

| 风险 | 对策 |
| --- | --- |
| 抽象过度，为不存在的组件预建扩展点 | 仅三个已知消费者；Connector 不进入此安装模型 |
| 错把领域支持当成通用交付 | 按当前实际 owner 重查；来源声明不能替代协议、材料和运行支持 |
| 迁移期出现双轨 | 任务里明确"迁移完成即删除旧路径与旧文案"，并做零残留检查 |
| 首次使用 Services 时的下载摩擦 | 首次需要仅提示安装，Human 显式触发下载；不在执行中静默下载 |
| 测试旁路被当成发布兜底 | 来源必须显式声明，状态标注，发布配置下不允许回退 |
| 与既有两个 active delta 的说法分叉 | 目标存在性归 `unify-preview-lifecycle`，Settings 分区归 `unify-workspace-runtime-graph`，本 change 只补关联完整性 |

## 非目标

- 不部署新的公共托管服务，不改变 Preview 协议与 capability 语义
- 不把 Chromium 或第三方依赖纳入受管组件
- 不为扩展点数量做设计，只覆盖当前三类组件（Preview web、Preview tauri、Tilt）
