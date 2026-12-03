# 实施任务

用户已授权独立工作树及分工实施。勾选仅表示所列工程工作有相应实现或证据；未勾选项保留原生验证/收口边界，不代表 Definition 确认或 Human Accept。具体命令与结果见 verification.md。

## 0. 方案交付

- [x] 按同一权限链路归集问题，记录已有证据和原生验证边界。
- [x] 对照 Codex、ACP v1 和仓库复用候选，明确能力与权威矩阵。
- [x] 编写 Proposed delta、实施批次、覆盖与恢复方案。
- [x] 完成本轮文档验证，并整理为仅含本方案的提交范围。

## 1. A — 实际能力和共同合约

- [x] 读取正在验证的 App 实际选中的 connector 及版本；App 安装版本、原生模式协商和 live 配置证据分别记录，不拿 staged 版本冒充运行版本。
- [x] 核验 denied-action retry、单请求失效通知和可选权限子集；记录已暴露、未暴露与未知，不引入未协商扩展。
- [x] 与 delegate-conversation-history-to-agents 合成同名 ACP Requirement，保留全部 surviving Scenario。
- [x] 定稿三档语义、fullAccess 残余 Human 请求处理，以及原生环境访问与 SDable 治理权限的区别。
- [x] 确定实际 Sessions 源/目标版本和历史来源；完成复用检查及需要时的文件拆分检查。

## 2. B — 请求、响应及历史原子替换

- [x] 删除标题/bool/首个同-kind option 的旧生产路径；在现有 Permission 分支保存实际 toolCall 和 options。
- [x] 使用 selected optionId / cancelled，显式校验原身份、有效性与选项；各 Provider 共用 wire 合约但保留本地语义。
- [x] 修改通用交互穷尽验证及权限历史投影；问答、Form、Url 保持原合约。
- [x] 按相邻版本登记升级：精确识别旧 title/action 来源，保留原 JSON 与历史身份，旧记录只读且范围未知。
- [x] 运行迁移成功、失败原子性、重启重试和历史业务回读；新版 Permission 不接受旧 payload 或旧 action 回退。

## 3. C — ACP 和 Host 请求生命周期

- [x] reader 仅解析与分发；等待移到现有 owner 的可取消完成路径，不阻塞通知/EOF。
- [x] 同一 Turn 的多个原生 Permission 请求独立登记，沿既有接纳顺序呈现；通用问答仍限制自身并发。
- [x] 回答先持久化，后向原连接交付；并发回答、重复决定、冲突决定和 Stop 竞争具有确定结果。
- [x] 显式拒绝、用户取消、源 Turn 结束、连接关闭、进程退出与回包写入失败保留不同事实。
- [x] 待批准期间 EOF/Stop 能完成收束；复用 AcpProcess 关闭和结构化错误，不吞回包写入失败。
- [x] 保留 Review 角色拒绝及精准 SDable MCP 已准入例外；不把这些检查宣称为原生只读隔离。
- [x] 三档模式沿既有新建、恢复及下一 Turn 协商路径生效；受管子任务继承已接纳父源 Turn。协议/Host fixture、直接 Codex 三档试验及原生 requestApproval 父子/后续 Turn 结果分别记录，不据此宣称全部真实模式组合通过。
- [x] 若实际连接支持原生精确重试，薄接入并测试相同拒绝身份/单次/再次审核；否则确认不可用提示且无假按钮。

## 4. D — 操作面板和后台可发现性

- [x] Permission 面板展示来源、操作、目录/目标、理由、选项真实范围及必要详情；不默认选择。
- [x] Projects 项目行与父会话行消费同一活请求摘要，复用投影失效、缓存/in-flight；删除仅靠当前页面轮询才能发现审批的路径。
- [x] 点击提示进入对应 Project/父 Session；新请求不抢焦点、切页、重排或丢失草稿。
- [x] 子详情保持只读，显示真实状态和返回父会话入口；多个子请求不互相消耗。
- [x] UI 重载/激活重取快照，取消/结束/断连后清理按钮；全局摘要不触发未打开 Project Store 的读取。
- [x] 自动审核拒绝展示理由与实际能力，超时不显示成安全拒绝，普通报错不合成审批。

## 5. E — 证据与收口

- [x] 已运行 OpenSpec 严格校验、delta Scenario/coverage 对齐、相称实现检查和现有 Catalog 的 Core/Host/前端构建。完整 Catalog 的既有 JSON 诊断失败按用户 2026-10-04 指示保留，本轮四项接线失败已经逐一复验通过。
- [x] 运行真实协议 fixture 和生产组件浏览器用例，保留初始失败及最终结果。
- [x] 在临时受控材料上验证隔离原生 App + 实际安装 Codex Connector：父级允许、子级拒绝、取消、等待时 Stop、后台导航及 Host 重启无幽灵请求。
- [ ] 原生 Provider 异常断连与多个受管子请求并发仍未观察；协议/Host fixture 的同类证明单独保留。
- [x] 对自动审核无法稳定诱发的结果保留 fixture/真实 Provider 证据区别，不声称验证未观察到的行为。
- [x] 对所有旧实时入口、bool/action 回退、按 kind 自动选择、伪拒绝转批准和双状态路径执行零残留检查。
- [x] 审查数据、角色、其他 Provider 和 active Change 边界；记录实际支持矩阵及独立 Reviewer 隔离限制。
- [x] 按通过的相关验证和用户明确保留的既有失败，收束仅含本任务的实现 commit；实际提交与合并结果以 Git 为准。Current 与 delta 不在本轮推广或归档，工程 commit 不代表 Human Accept。

## 6. OpenCode 与插件共存

- [x] 归集固定 build 映射、恢复覆盖及未实现全权声明，先更新本 Change delta。
- [x] 删除固定 Agent 映射，收敛支持范围并适配相关调用方测试。
- [x] 通过生产 Host 协议 fixture 验证新建、恢复、配置失败/重试及权限批准、拒绝、取消。
- [x] 完成原生与插件环境的真实 Agent 审批及恢复验证。免费 opencode/big-pickle 两组均通过；先前测试配置触发的免费服务拒绝和凭据失败原样记录于 verification.md。
- [x] 完成 OpenSpec、Scenario coverage 和相称实现检查，独立 commit 收束；实际提交以 Git 历史为准。
