# Tasks

本次按交付工作区设计实施，验证记录见 [verification.md](verification.md)。未勾选项保留其尚未执行或需要联合验收的事实，不由工程 commit 推断完成。

## 1. 提案与边界

- [x] 1.1 已有历史边界审计记录；它不证明当前接线或本轮实现完成，后续按实际 owner 重查。
- [x] 1.2 实施前重查 2026-09-28 职责重组后的 Current `managed-component-delivery`、`workspace-runtime`、`change-workspace-presentation`、`preview-runtime`、`application-settings` 与 active delta，确认来源模型与 `configure-local-preview-catalog` 的收口方式；原清单只列 `preview-runtime` 是提案时的归属。
- [x] 1.3 实施前复核相关 Current/active delta；本轮已同步 workspace-runtime 的 Tilt 缺失条款及 owner 初始化提案，后续合并/推广须保留双方完整 Scenario，不能让较早 delta 恢复旧失败语义。

## 2. 通用交付能力

- [x] 2.1 提炼三个实际消费者的交付声明与共同操作；保留领域支持/协议校验，不建立未知组件扩展协议。
- [x] 2.2 来源种类与选择顺序：发布来源与测试来源显式声明，状态标注实际来源，发布配置下不静默回退
- [x] 2.3 完整性验证：sha256、大小与签名；验证失败不发布
- [x] 2.4 原子安装与更新：staging → 原子切换 → 提交前失败保留；卸载提交后清理按 guard-preview-bundle-uninstall 收口，不恢复已移除身份。
- [x] 2.5 引用保护：任何被未结算执行引用的组件不可卸载
- [x] 2.6 依赖模型的通用与专属分层：通用前置与组件专属条件
- [ ] 2.7 退出与进行中安装的收口语义，复用共享执行边界

## 3. 迁移 Preview Runtime

- [x] 3.1 Web/Tauri 保留 Preview 注册表及专属身份，复用共同下载、校验和原子发布操作，保持既有签名、安装与版本行为
- [x] 3.2 保留 Preview 专属语义：protocolVersion 兼容、必需文件清单、entry、capability 声明、capture 目录
- [x] 3.3 删除重复交付实现及候选版本取值；Preview 专属身份、协议和运行分派保持领域 owner。
- [x] 3.4 复核 `configure-local-preview-catalog` 已于 2026-09-26 归档，复用其 Current 来源边界并在本 Change 承载新增投影
- [x] 3.5 零残留检查：无重复交付/版本权威、旧来源回退与旧发布入口；不删除仍有职责的 Preview 类型。

## 4. 接入 Tilt

- [x] 4.1 Tilt 使用固定上游版本/平台资产与来源、许可证、实际摘要生成签名条目；同一资产跨 App 复用，不因 App 发版重打包或重复上传。
- [x] 4.2 删除 `managed_tools::tilt()` 的 App 资源路径与"repair the SDable installation"措辞
- [x] 4.3 启动 Service 前检查组件状态：缺失或版本不符时给出显式安装引导，不静默下载；安装成功后由 Human 显式重试启动。
- [x] 4.4 保持 Tiltfile 语义、owner 回执与孤儿恢复不变；保持"非本 Host 所有权即失败关闭、不自动重放"
- [ ] 4.5 把 Tilt 引擎与 Service 监督接入 shared 执行边界（与 `unify-managed-process-execution` 的登记行对齐，删除 `stop_resource` 内的阻塞等待）

## 5. 界面与文案

- [x] 5.1 把 Preview 专属面板泛化为组件面板：名称、状态、版本、操作与缺失引导
- [x] 5.2 来源标记保留并泛化（发布来源 / 本地测试）
- [x] 5.3 缺失提示出现在需要该组件的上下文；不出现错误弹窗、不堆到无关界面
- [x] 5.4 中英文案与既有的"空即无"呈现规则一致

## 6. 验证

- [ ] 6.1 组件级验收：成功、校验失败、取消、超时、安装中断与恢复
- [ ] 6.2 缺失路径验收：Preview 缺失与 Tilt 缺失都表现为可恢复状态并提供引导，且无错误
- [x] 6.3 引用保护验收：运行中引用时拒绝卸载，结算后可卸载
- [x] 6.4 来源验收：发布来源与测试来源的选择顺序、标记与最低限度的回退禁止
- [x] 6.5 真实路径验收：Tilt 跨 App 复用、显式安装后启动 Service、停止后卸载；Preview 两条 Runtime 的安装/更新/卸载。
- [ ] 6.6 与 `unify-managed-process-execution` 的联合验收：退出确认覆盖安装中与运行中的组件
- [ ] 6.7 运行 OpenSpec 校验与受影响测试，确认 Current、delta 与实现语义一致

## 7. 启动要求与组件分组

- [x] 7.1 组件分组：基础组（恰好一个组件）与预览组（每个预览能力一项），并让来源清单与状态携带分组
- [x] 7.2 启动要求解析：基础层（所有服务目标共享，1:1）与服务目标层（服务目标声明的组件引用，N:M）
- [x] 7.3 Change 区域职责分离：只呈现服务目标存在性与关联完整性，不呈现基础组件名称或安装状态
- [x] 7.4 关联完整性检查：服务目标缺少组件引用时呈现建立关联的入口，而不是组件安装入口
- [x] 7.5 组件状态仅在启动时解析：缺失或版本不符时进入可恢复状态并给出该组件的安装入口
- [x] 7.6 与 `unify-preview-lifecycle` 的服务目标存在性投影对接，不重复实现无目标判定
- [x] 7.7 与 `unify-workspace-runtime-graph` 的 Settings 分区对接：组件分组在该结构内归属，不新增第三套分区
- [ ] 7.8 验证：无服务目标、有目标无关联、有目标有关联但基础组件缺失、目标与关联齐备四种情形

## 尚未由本轮证明的范围

完整取消/超时/退出中安装联合验收、原生空 Service 与各生命周期入口，以及完整 Catalog 最终结果仍以验证记录为准。4.5 与 6.6 的 shared 执行边界联合工作继续归相应 active Change，本次没有另建监督机制。6.5 的真实路径分别由原生 IPC 与 Host/Tilt 执行测试证明，不宣称每条路径均在原生 UI 逐项完成。

## 2026-10-07 分项 Current 推广

- [x] 将声明、来源、完整性、材料声明、版本不可用、本地来源和只读安装信息的 7 个完整 Requirement 推广 Current，删除对应 delta，并保留原有 Scenario。
- [ ] 其余启动准入、引用与退出生命周期完成联合验收后再推广，不由本次合并推定完成。

具体范围和验证见 [推广记录](../reorganize-delivery-workspaces/current-promotion.md)。
