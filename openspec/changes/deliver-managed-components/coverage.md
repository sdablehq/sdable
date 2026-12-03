# Scenario coverage

2026-10-07 已将声明、来源、发布前验证、Preview 材料与来源投影的 7 个完整 Requirement 推广 Current；本 Change 仅保留其余 Proposed 差量。推广清单及逐项证据见 [Current 推广记录](../reorganize-delivery-workspaces/current-promotion.md)，实际下载、安装、原生及未验证范围见 [验证记录](verification.md)。原先“删封闭枚举即可增加任意组件”的工程方案已收窄；领域支持仍须真实实现和验证。

| Proposed Scenario | 责任边界 | 后续验收 |
| --- | --- | --- |
| 更新中断 | staging → 原子发布 | 故障及重启后只有最近完整版本有效 |
| 卸载一个组件 | 安装身份/清理 owner | 只清理本组件；Preview 按 guard-preview-bundle-uninstall 验收提交后语义 |
| 运行中引用阻止卸载 | 实际执行占用 → 卸载入口 | 拒绝并说明来源，不停止运行 |
| 引用结算后允许卸载 | 已结算占用 → 卸载入口 | 明确无占用后可卸载 |
| 组件缺失时启动依赖它的执行 | 启动解析 → 所属状态 | 未就绪与显式安装入口，不隐式下载 |
| 版本不符 | 实际版本 → 组件状态 | 不要求重装 App；更新资格依实际支持事实 |
| 依赖未满足 | 领域依赖 → 设置入口 | 指向实际缺失，不能用组件重装掩盖 |
| Preview 组件缺失 | Preview 状态 → 关联 UI | 只在 Preview/Settings 上下文提示 |
| 同一缺失被多处依赖 | 同一 Host 事实 → 多处投影 | 保持同一可操作入口，不造多份状态 |
| 基础组只有一个组件 | 用途声明 → 启动要求 | 当前基础组件 Tilt 由服务目标共享 |
| 分组决定设置中的归属 | 组件分组 → Settings | 沿既有分区，不新增第三套层次 |
| 启动时基础组件缺失 | 服务/关联检查 → Tilt 安装事实 | 可恢复缺失；不在 Change 构造错误 |
| 启动时目标专属组件缺失 | 目标声明 → Preview 安装事实 | 精确指向该 Service 与 Bundle，其他组件不变 |
| 多个 App 发布复用相同 Tilt 资产 | 固定上游材料 → 发布目录/安装读取 | 相同资产地址/摘要复用，App 升级不重下载或覆写 |
| Tilt 安装失败不回退 App 内嵌材料 | 下载/验证/提交 → 安装读取 | 来源、签名、摘要、平台与中断失败；重开后旧安装不变，无旧内嵌回退 |
| 显式安装后重新启动 Service | 安装完成 → Human 重试启动 | 不自动启动；原生 App 中真实 Service 启动、停止、占用拒绝与卸载分别记录 |

本轮补齐 workspace-runtime 对 Tilt 缺失准入的完整修改，并保留其启动要求与 Change 展示场景；完整映射见下表。表内映射区分已有 Scenario 与新差量；执行结果以 verification 为准，不能由映射存在推断验收通过。

设计校验与实际验收分开：Fixture 可证明失败分支，真实下载/安装、原生 Service/Web/Tauri 与实际 Agent 验证分别记录。只有推广记录中的完整 Requirement 已进入 Current，其余仍为 Proposed。

## workspace-runtime 与 Change 展示 delta

| Proposed Scenario | 责任边界 | 后续验收 |
| --- | --- | --- |
| 准备失败与恢复 | Tilt 编排 → 依赖图 | 保持已有准备重试与成功回执，不因交付重组改变 |
| 独立分支 | Tilt 编排 → 服务就绪 | 失败只阻断依赖分支，独立分支可运行 |
| 多 Attempt 隔离 | Attempt 身份 → 运行目录/端口/日志 | 单一 Attempt 停止或重启不影响另一实例 |
| 首次启动由编排确定运行目录 | owner 初始化 Change → 启动 | 复用该 Change 的代际场景，既有结果不作为缺失安装证据 |
| 首次启动失败后显式重试 | owner 初始化/恢复 → 新 generation | 保留旧材料与占用核查；失败后显式重试 |
| 启动所需 Tilt 缺失 | 组件事实 → 启动准入 | 明确替换 Current 的缺失失败分支；无 Service 时不要求 Tilt；不静默下载/回退 |
| 一个基础组件服务多个服务目标 | 启动要求解析 | 同一 Attempt 基础要求只解析一次，各服务解析其组件 |
| 服务目标缺少组件引用 | 关联完整性 → 启动资格 | 指明目标缺失，其他目标不被改写 |
| 没有服务目标 | Change 服务区域 | 保持服务选择入口，不显示组件安装入口 |
| 存在关联不完整的服务目标 | Change 服务区域 | 提供建立关联入口，不混为组件安装 |
| 服务目标与关联齐备 | Change 服务区域 | 显示可发起启动；组件安装状态只在实际启动解析 |

workspace-runtime 的 MODIFIED Requirement 同时保留 Current 三个场景及 owner 初始化提案的两个场景，防止任一后续推广覆盖另一方。新增缺失准入及安装行为已实现，原生空 Service 与完整生命周期入口仍未完成联合验收；此前 owner 回归不单独构成本 Change 的验收。

## 已推广的材料声明与来源投影

材料声明、版本不可用、本地测试来源和只读安装信息的完整 Requirement 已进入 [Current](../../specs/managed-component-delivery/spec.md)。归档内声明为新的不可变制品数据；现有 InstalledManifest 与 Service 持久 payload 不扩字段，不执行历史补齐。具体 Scenario、执行结果和局限见 [推广记录](../reorganize-delivery-workspaces/current-promotion.md)。
