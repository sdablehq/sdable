# 统一 Preview 与 Tilt 的受管交付

2026-10-07 状态：本 Change 的 7 个完整 Requirement 已按 [推广记录](../reorganize-delivery-workspaces/current-promotion.md) 进入 Current，对应 delta 已移除；其余条款仍为 Proposed。以下历史验证的执行边界保持原样。

状态：Proposed；设计后已获授权实施，实际验证与尚未完成的边界见 [verification.md](verification.md)。Tilt 作为固定上游资产独立分发，Connector 继续由 agent-connection 的独立 Change 拥有，二者不共用一套新安装协议。

## Why

SDable 现在有两类"可独立安装的组件"，交付方式完全不同。

Preview Runtime（web / tauri）走 `preview_bundle` 的完整交付链：签名 catalog、sha256、原子安装、版本目录、依赖检查、Settings 面板与卸载引用保护。

Tilt 当前随 App 作为固定上游资源交付，由 `managed_tools::tilt()` 从资源目录读取。独立下载的直接价值是减少 App 首次下载体积，并让相同版本/平台的资产跨 App 发布复用；这不要求 Tilt 跟随 App 版本或成为 SDable 自产产品。

同一产品里因此存在两种心智：Preview 缺失时是可恢复的状态与安装引导；Tilt 缺失时是要求用户重装 App 的错误。而 Tilt 只在存在 Preview / Service 的场景被使用，它本应属于同一类可缺失、可下载、可更新的组件。

工程实施应复用 Preview 已有的签名、完整性、原子安装与占用边界，只提炼 Web、Tauri、Tilt 三个实际消费者需要的共性。领域支持、协议和必需材料仍由相应 owner 校验，来源清单不能自行创造未知组件的运行能力。

## What Changes

- 原提案将 `managed-component-delivery` 列为新增能力；2026-09-28 Current 职责重组后，它已拥有 Preview Bundle 交付基线。本 Change 继续拟议组件身份与来源、完整性与签名验证、原子安装/更新/卸载、引用保护、缺失即状态、作用域内提示，以及退出与进行中安装的通用收口边界。
- Preview web 与 Preview tauri 复用共同交付操作；删除重复的交付实现和版本取值，保留 Preview 领域的类型、协议与材料校验，不把删除所有类型化分支当作完成目标。
- Tilt 从 App 内资源改为受管组件：首次需要时仅提示安装，由 Human 显式触发；复用现有签名与安装机制，删除 `managed_tools::tilt()` 的资源目录路径及其"重装 App"措辞。
- Tilt 来源绑定固定上游版本、平台、架构、原始来源和实际资产摘要。同一资产可供多个支持它的 App 使用，App 发版本身不触发 Tilt 更新或重复上传；上游资产准备保留来源和许可证。
- 保留测试阶段的本地来源，但作为**显式声明**的旁路：状态中标注来源种类，发布配置下 SHALL NOT 静默回退。
- 任何组件缺失或版本不符时，SHALL 在所属上下文呈现可恢复状态与引导，SHALL NOT 产生错误。
- 组件按用途分组：基础组（恰好一个组件，当前为 Tilt）与预览组（每个预览能力一项）。
- 把启动要求解析为基础层与服务目标层，并规定 Change 区域只呈现服务目标与关联、组件状态只在启动时解析；三条 Proposed Requirement 分别归 `workspace-runtime`、`change-workspace-presentation` 与 `managed-component-delivery`，不新立能力名。

## Capabilities

### Modified Capabilities

- `managed-component-delivery`：在 Current 的 Preview Bundle 来源、安装与版本语义上，拟扩展通用组件的来源、验证、安装、更新、卸载、状态、提示边界与用途分组；"组件状态只在启动时解析"仍为 Proposed。
- `workspace-runtime`：新增 Proposed 的"启动要求由基础层与服务目标层组成"；完整修改「Tilt 执行 Attempt 依赖图」的缺失准入分支，由原“明确失败”改为可恢复未就绪与显式安装，保留 Tiltfile、owner 回执与孤儿恢复。
- 与 active `fix-tilt-owner-initialization` 同步共享 Requirement 的缺失分支，其目录初始化和代际重试 Scenario 保留；这些既有测试不证明新增缺失/安装行为。
- `change-workspace-presentation`：新增 Proposed 的"Change 的启动区域只呈现服务目标与关联"。
- `preview-runtime`：保留 Preview 实例的可用性、控制与捕获，不承载上述三条新增 Requirement。

`managed-component-delivery` 中关于缺失的部分同样是既有 Current 语义的**泛化**，不是替代：Current 的 `managed-component-delivery` 已经规定"所需 Preview Bundle 尚未安装时 Preview 保持不可用并呈现 Settings 安装入口，且不在执行路径静默下载"；Current 的 `application-settings` 已规定"失败保留在对应区域、另一区域不被改写"。新增部分把这条语义扩展到 Tilt，并显式修改 Current workspace-runtime 原有“缺少 Tilt 明确失败”的分支；这是一项尚未成立的产品变化，不能仅由 Preview 的既有行为推断已支持。同时保留服务目标与关联的职责分离。

## Impact

- 影响 Desktop Host 的 `preview_bundle*`（提炼实际共用的交付操作）、`managed_tools`（删除 Tilt 资源路径）、`commands/preview_runtime.rs` 与 `commands/attempt_runtime_lifecycle.rs`（安装引导代替错误）、Settings 面板与 i18n 文案、以及发布脚本中 Tilt 的构建期清单与签名输入。
- 影响启动要求的解析位置：`ProjectServiceDefinition.bundle` 已有的组件引用被复用为服务目标层；基础层要求为新增解析；Change 区域的呈现与 `ChangeRuntimeSelection` / `AttemptRuntimeBasis` 的服务目标存在性投影对接。
- `configure-local-preview-catalog` 已于 2026-09-26 归档；本次复用已成立的显式本地来源边界，并在本 Change 维护新增来源投影差量，不重复创建或归档该 Change。
- 与 active change `unify-preview-lifecycle` 分工：服务目标存在性投影与"无服务目标时拒绝独立启动"由该 change 拥有，本 change 只补服务目标与组件之间的关联完整性。
- 与 active change `unify-workspace-runtime-graph` 分工：Settings 的「工作区 / 环境包」纵向分区与默认目标编辑由该 change 拥有，本能力的组件分组只在该结构内归属，不新增第三套分区。
- 不引入新的公共托管服务或通用插件/下载框架；不改 Preview 协议与能力声明；不为未知组件预建扩展点；不保留 bundled 与 downloaded 的双轨实现。
- [交付物工作区设计](../reorganize-delivery-workspaces/design.md) 拥有源码/构建组织；本 Change 拥有 Tilt 的运行期缺失、安装、复用与恢复语义。Connector npm 制品与客户端兼容性由 [Connector Change](../bind-codex-connector-to-sdable-release/proposal.md) 拥有。
- Preview 卸载提交后清理与恢复遵循 active `guard-preview-bundle-uninstall` 的边界；本 Change 不恢复已提交移除的身份，也不创造另一条清理状态路径。
