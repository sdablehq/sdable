# OpenCode 与插件共存的适配修订

日期：2026-10-07。状态：Proposed，用户已授权施工。此为外部工程流程，不代表原生 SDable Definition、Ready 或 Human Accept。

## 问题归集与责任边界

| 同一根因的表现 | 触发与证据 | 最早责任边界 |
| --- | --- | --- |
| 首句之前失败 | OpenCode 1.18.16；本机 oh-my-openagent 4.19.4 将 build 设为隐藏子 Agent；Host 仍请求 build | OpenCodeProvider 将 Agent 身份误作为权限表示 |
| 恢复时覆盖原生 Agent | configure_session 在新建和恢复后调用同一固定映射 | 同一 Provider mapping |
| 全权能力声明无对应实现 | requestApproval/fullAccess 都仅选择 build；ACP 配置没有独立全权或自动审核选项 | Provider 支持范围与实际映射不一致 |

## 成熟协议与最小实现

ACP configOptions 由对端声明值和默认值；客户端可保留默认行为。OpenCode mode 对应可见主 Agent，permissions 是独立 allow/ask/deny 策略。复用已有 Custom Provider 返回无模式映射的模式，删除 OpenCode 的固定 build 映射，并只声明当前已实现的 requestApproval。复用共享配置校验、会话恢复、权限请求路由与错误投影，不新增状态、存储版本、插件识别或原生 Agent 选择器。

对已发出的原生权限请求，继续传递原始选项与 selected/cancelled。不会通过 Host 无条件代答、修改全局 permission、禁用插件或猜测模式名称实现 fullAccess。未来原生全权能力的增加必须另有已验证映射。

## 实施与证据

1. 先更新本 Change 的两个 delta、coverage 与任务。
2. 修改 OpenCode Provider 支持范围及模式映射，适配同一规则的现有协议/组件用例。
3. 通过生产 AcpHost 与严格协议 fixture 验证原生/插件默认值、新建/恢复、显式配置错误及权限批准/拒绝/取消。
4. 在临时合成工作区通过安装的 OpenCode，分别用原生控制组与现有插件环境验证新建、恢复及审批；控制组的纯模式仅用于测试，不进入生产启动。
5. 验证保持测试、真实 Agent、原生 App 与生命周期事实分离，按任务边界提交。

本修订复用本 Change 已拥有的 Provider permission mapping Requirement，避免新建相互覆盖的 active delta。Current 暂不推广；历史验证记录保持原样，新增结果写入 verification.md。

## 来源

- [ACP Session Config Options](https://agentclientprotocol.com/protocol/v1/session-config-options)
- [OpenCode 1.18.16 ACP 配置项](https://github.com/anomalyco/opencode/blob/v1.18.16/packages/opencode/src/acp/config-option.ts)
- [OpenCode 1.18.16 ACP 新建与恢复](https://github.com/anomalyco/opencode/blob/v1.18.16/packages/opencode/src/acp/service.ts)
- [OpenCode 原生权限](https://opencode.ai/docs/permissions/)
- [Oh My OpenAgent 配置](https://github.com/code-yeongyu/oh-my-openagent/blob/dev/docs/reference/opencode-config.md)
