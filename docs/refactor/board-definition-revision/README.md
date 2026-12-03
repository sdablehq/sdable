# Board Definition 精确修订提案

状态：待通过真实治理路径提交与 Human 确认；未修改冻结记录或受管工作区。

从本机 Core 只读快照取得：Change `change:02d10a2c641e`，OpenSpec `board-projects-3c4ae1ed4a91`，revision 34，Running / AwaitRun，无 pending revision。提交前必须重新读取当前 revision，不能将此快照当成永久有效的基础。

`proposal.json` 保留完整 Contract、proposal/design/tasks 和未变 Scenario，仅从第三条 Requirement 的 Proof method / Expected observation 删除真实全屏调用次数承诺。`spec.diff` 展示精确两处改动。保留用户可观察的普通窗口 → Board 原生全屏 → 普通窗口，以及手动退出、同次访问、过期操作保护。

通过该 Change 会话的 `sdable_propose_definition_revision` 提交完整对象，等待 Host 校验并展示。Human 在执行页的 Definition 修订面板核对精确内容后，点击明确的批准并应用操作。此批准不是 Human Accept。冻结修订生效后才可在受管工作区同步 coverage：删除调用次数的证明要求，保留可观察行为及针对性失败/过期操作测试；不将次数要求移到 backlog。

本文件和 JSON 只是可审阅提案，不构成 Definition、Current、Ready 或验收事实。实际提交回执和确认版本尚未取得。

2026-09-09 实际进展：新版 Host 中已保存精确修订意见，界面返回“已保存 · 供工具边界或 Run 读取”。第一次 Core Run 在 Agent 派发前因 Service 环境找不到 Cargo 失败；随后从具备工具链的 Shell 重启同一 Host，但第二次 Run 被自动审批审查拒绝。尚无真实 MCP 提案回执，未确认冻结 Definition，未请求 Ready 或 Accept。后续须取得该具体重试授权并重新读取 revision。
