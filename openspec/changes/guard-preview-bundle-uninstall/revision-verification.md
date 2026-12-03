# 用户反馈修订验证

日期：2026-10-02。基于首版方案 fca784c3，按用户反馈修订资源边界与升级交互；状态为 Proposed，仅修改方案文档。

## 本轮语义变化

- Host 资源层只负责已支持资源的身份、登记、终止和核验；平台适配器可以依赖其后端，不解析 Bundle 配置、目录、readiness 或按 Bundle 身份分支。Bundle 继续拥有配置到平台请求的映射。
- 原“升级先确认并收束完整影响范围”整条拟议 Requirement 由“升级仅在目标 Bundle 无占用时执行”替代；原“发布前停止部分运行后失败”改为“发布前失败或取消”。这是用户明确调整的升级策略，不保留旧停止流程。
- 有占用或占用未知时禁止升级并在按钮附近持续解释，停止由用户在原入口完成；资格恢复不自动执行升级。Host 复用统一占用查询与使用锁处理直接调用和竞态。
- Current 不推广；原卸载保护与同一 Attempt 再次启动的仍适用 Scenario 保留。新增资源边界验收 2 项，当前共 69 个 Scenario（主 Change 59，协调配置 10）。

## 校验

| 检查 | 结果 | 范围 |
| --- | --- | --- |
| `OPENSPEC_TELEMETRY=0 openspec validate guard-preview-bundle-uninstall --strict --no-interactive` | 通过 | 主 Change 的 Proposed 差量 |
| 同一严格命令检查 `clarify-preview-runtime-configuration`、`encapsulate-tilt-supervision`、`unify-managed-process-execution` | 三项均通过 | 配置、监督和进程边界的协调文档 |
| 逐能力 / Requirement / Scenario 对照 coverage | 69 / 69，无缺失、额外或重复 | 是验收计划完整性，不是产品测试通过 |
| MODIFIED 对照 Current | 8 个 Requirement 的 30 个 Scenario 身份保留 | Current 文件未改 |
| 对照首版仍适用 active delta | 卸载保护 4 个、协调配置 10 个 Scenario 身份保留 | 过时的升级停止流程按上述用户反馈替换 |
| 内部相对链接与改动范围 | 通过 | 仅四个关联 Change 内的 Markdown，未改 Current、quality、产品源码或运行数据 |
| Current Catalog `validateDefinitions` / `validateCatalog` | 结构错误 0；1548 Scenarios / 39 Definitions / 2 Sets；36 needsMaintenance | 改动前后相同；既有维护项不在本次范围内，未进一步调查 |
| `git diff --check` 与 staged diff 审查 | 通过 | 只提交本次方案修订 |

完整性核对使用一次性只读脚本解析 Spec / coverage 身份、保留场景、内部链接和 Git 路径，不新增运行时检查或源码字节门禁。原“停止并升级”的 Requirement、其停止范围数据和排空流程已从当前方案删除；历史记录明确保留原校验含义。

## 证据边界

这是方案修订，产品代码与 UI 尚未施工。缺包原生回收、真实 Agent、平台资源、并发升级和故障恢复仍需按 [coverage.md](coverage.md) 与 [tasks.md](tasks.md) 实际执行。首版校验保留在 [plan-verification.md](plan-verification.md)，更早卸载保护结果保留在 [verification.md](verification.md)。Git commit 不代表产品实现、Human Definition 确认、Accept、合并或发布。
