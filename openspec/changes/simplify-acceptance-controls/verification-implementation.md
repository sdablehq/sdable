# 实现验证记录

日期：2026-10-12。状态：授权实施、集中验证与独立 CR 进行中；不得推断 Human Accept、Current 或发布。

## 范围和责任

用户在 Spec 交付后授权独立 worktree、gpt-6.1-sol 子任务、主 Agent 协调，独立上下文 CR 无误后合入 init。分支 codex/acceptance-controls 基于已提交的基础变化实现 c95f2d32d。Core 负责意见与围栏；Host 负责执行、进程和恢复；UI 负责交互投影；主 Agent 负责共享模型、预检诊断、Catalog、验证及整合。各自以独立提交交接。

## 问题归集

| 原因 | 所属边界的修正 | 验证边界 |
| --- | --- | --- |
| 意见被 UI/Host/Core 重复当作 Accept 门禁 | 删除三层意见阻断，保存/读取仍绑定 Candidate，Rework 不变 | Core 邻近及生产 UI 浏览器，原生独立 |
| 项目锁事务用未加载的空 Work 参与持久校验 | Core authority-only 事务明确无 Work 范围；实际 Work 事务保留原校验 | 真实 Action/Evidence/Review/Candidate 图保持及原过期快照拒绝 |
| unresolved receipts 冒充活动执行 | 预检读取真实 WriterLease，历史保留在原 Change | Core/Host 与真实进程 |
| 同 holder 复用 fence 可让旧 Drop 释放新锁 | acquire 推进已有 epoch，无存储结构变化 | 内存与 SQLite 重启，旧释放/结算拒绝 |
| 外部同步进程停止未被实际收束 | 同一 owner 设置总预算与有限停止等待，进程 reap 后释放 | 真实进程、专用进程组 EOF；不替代 App 整体异常退出 |
| A 已 FF、B 推进后 A cleanup 恢复误要求旧 HEAD/workspace | 祖先回读后仅完成剩余步骤，真实 dirty/分支/祖先仍检查 | 真 Git 与持久回执、预检 |
| 预检丢弃错误来源 | 读取/工具错误透传 ErrorInput，valid=false 保留 issues，UI 消费 ErrorProjection | 真实 Git/Node 到 CommandError 与浏览器详情 |

## 已执行检查

Core 初批 review 4/4、finalization 5/5、writer 查询 1/1；fence 补充 2/2、finalization 5/5。UI TypeScript 通过，初批浏览器 30/30、停止/迟到补充 2/2。Host check --tests 通过，focused acceptance_ 17 passed / 1 failed，失败来自原预检 fixture 给多个步骤使用相同效果描述从而复用 receipt 身份；生产描述包含步骤身份，主 Agent 修正 fixture 并保留该失败，最终复验待执行。

首轮 Core 独立 target 编译 ENOSPC 中止，不视为通过。只清理本任务新建且无占用的 target；之后外部上下文按其授权释放缓存，本任务没有删除其他工作区缓存。

上述 focused 结果不覆盖后续整合，最终 Catalog 与原生结果另记。

## 模型与持久边界

AcceptExecution 是 Host 活动投影，Core runtime/projection 不把它写入 Authority。预检 issues/holder 是读取结果；意见 Option 读取不改变存储。lease 复用已有 epochs/fence。没有新增持久格式、字段或迁移；基础变化分支已有 v10 仍归原 Change，本任务不重编号。

## 待完成

集中 Catalog、OpenSpec/coverage、原生和真实 Agent 路径、独立上下文 CR、最终提交与安全合入 init。Current、Human Accept 及发布仍独立。

## 整合 focused 复验

13 projects / 805 maintained sources 的 TypeScript 全部通过。整合 Host acceptance_ 首轮 20 passed / 1 failed；原失败实际指向生产项目级 lease 释放事务，用空 Work 校验真实 Work。Core dea510a14 在正确事务边界修复，真实业务 Work 4/4 与原 stale Work 拒绝 1/1 通过；整合后原失败用例重新实际执行通过。新增后台 hook 实际 PID 退出、停止与 deadline 三项进程测试 3/3 通过。

三个 active Change OpenSpec strict 均 valid、issues=[]；本 delta 37/37 唯一 Scenario 映射与本 Change 内部文档链接通过。相邻历史 coverage 的 .test-results 链接在新隔离 checkout 未携带原文件，首轮跨全部历史链接检查因此失败；保留记录，不改写历史产物或扩大修复范围。

## Committed dependency integration

Merged the committed basis-change tip 9f5a1e6c1, including current init afe501cbb and the dependency owner's fixture corrections. The first merged acceptance run retained 25 passed / 3 failed: two fixture expectations counted owned preparation refs as unrelated target changes; one real OpenSpec fixture lacked its required sections. The dependency fixes retain external-ref/head and original-material checks and make the OpenSpec source valid. Re-execution: 28/28 passed (cargo test -p sdable-desktop --lib --no-default-features acceptance_ -- --test-threads=1), including production preparation, unknown-effect readback and typed cleanup failures.

Preparation remains under the bounded execution owner. Its cleanup callback is consumed once after actual process resources finish, preventing an old cleanup from clearing a newer preparation. Both primary and cleanup errors remain visible. Three affected OpenSpec deltas passed strict validation after merge. This result predates the final process-group identity correction and does not establish final Catalog or native acceptance.
