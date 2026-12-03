# 进程内锁方案的 Spec 验证

状态：本轮仅修订 Proposed 文档。运行时施工、产品测试、独立上下文 CR 和合入 init 继续暂停；Current、Human Accept 与发布未由本次提交推进。

日期：2026-10-12。分支：codex/acceptance-controls。本轮文档基线：d4460f582。用户确认完整实际执行开始取得进程内锁、结束释放、Host 崩溃后锁消失，并从原 Change 按真实结果恢复。

## 实际检查

| 检查 | 结果与范围 |
| --- | --- |
| OpenSpec strict | simplify-acceptance-controls、allow-accept-after-basis-change、align-evidence-review-contract 均 valid=true、issues=[]、exit 0 |
| Scenario coverage | 本 delta 4 个 Requirement、42 个唯一 Scenario；coverage 42/42，无缺项、重复或额外映射；每行均标明本轮产品验证未执行 |
| 条款保留 | 仅修改“验收互斥绑定执行生命周期并保持有界”；另外 3 个 Requirement 的完整正文及资格 RENAMED 与 d4460f582 相同，两个相关 Change 本轮无改动 |
| active 唯一归属 | 本分支 active ready-acceptance delta 中，本 Change 的 4 个 Requirement 及资格 RENAMED 均只有本 Change 一个 owner |
| 单独应用预览 | 官方 buildUpdatedSpec 在内存分别重建：本 Change added=2、modified=2、renamed=1；基础变化 Change added=2、modified=4；align modified=1；均通过官方 Validator，无 ERROR/WARNING |
| 组合应用预览 | 三份 ready-acceptance delta 的六种顺序均通过官方 Validator，均得到 12 个 Requirement、103 个 Scenario；逐 Requirement 完整正文相同，新增条款排列可随顺序不同 |
| 预览诊断 | 应用预览 warnings=[]；各组合的 Validator 均为 errors=0、warnings=0、info=6，INFO 未当作产品验证通过 |
| Current 与历史记录 | openspec/specs/ 未修改，预览结束后确认真实 Current 内容不变；首轮 Spec 与历史实现验证记录原文保留 |
| 方案收敛 | design 与 delta 使用进程内互斥及显式原地恢复；已删除被取代的 lock-repair-plan.md，其原版本保留在 Git 历史 |
| 链接、范围与空白 | 6 份新增或修改文档的 15 个相对链接均可访问；本轮文档无个人绝对路径或凭据模式命中，git diff --check 通过；改动仅限本 Change 的 Spec 文档 |

strict 使用本工作区已有的 OpenSpec CLI，关闭 telemetry，分别执行：

    validate simplify-acceptance-controls --strict --no-interactive --json
    validate allow-accept-after-basis-change --strict --no-interactive --json
    validate align-evidence-review-contract --strict --no-interactive --json

coverage、条款保留和唯一归属由只读 Node 检查执行，基线正文通过 git show d4460f582 读取。组合预览调用本工作区已有的官方 findSpecUpdates、buildUpdatedSpec 与 Validator，仅在 Node 进程内替换目标读取内容，没有调用写入、archive 或推广 Current 的 API。Git 启动器输出过 macOS 临时缓存受限诊断，读取与所有断言实际 exit 0。

## 本次固定的边界

- Host 存活时，实际执行取得锁并在可写执行结束后释放；停止或超时只有确认实际退出才释放，未确认则有界返回原诊断。
- Host 整体崩溃或被终止后，原进程内锁消失。重启不恢复历史活动锁、不自动续跑；原 Change 保留中断现场和明确恢复入口。
- 恢复重新持锁、核对原依据和真实结果，只继续剩余工作。效果已发生但回执缺失时先回读；无法确认时保留现场与具体诊断。
- 不提供跨 Host 进程持续互斥、旧子进程自动终止或自动接管保证。旧身份围栏与迟到结算拒绝继续保留。

本次未执行运行时、真实进程、Core/Host/前端产品测试、原生 App 或真实 Agent 路径。42/42 表示验证计划完整；暂停代码仍须在后续获准施工时按新 delta 调整并重新验证。[首轮 Spec 验证](verification.md) 与 [历史实现记录](verification-implementation.md) 只表达各自阶段结果。

[任务](tasks.md) 中实施与产品验证仍为未完成；本次 commit 仅收束上述 Spec 文档。
