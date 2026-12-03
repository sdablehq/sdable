# Agent 持有会话正文，SDable 持有治理事实

## Why
SDable 是多 Agent 的本地工作界面。普通正文、思考、工具输出与压缩记录同时保存在 Agent 与 SDable 中，使展示扩展不断牵动本地持久格式。用户已选择 Zed 的外部 Agent 模式：通过 ACP 恢复会话，接受 Agent 历史不可用的产品边界；Definition、Human 决策、权限与执行治理不依赖 Agent 历史。

## What Changes
- **BREAKING** 停止本地完整 Transcript、正文 checkpoint 与 correction branch 持久化；删除以本地 Transcript 创建替代 Provider Session 的恢复路径。
- 历史读取模式按 [公共读取契约 Change](../unify-agent-history-read-contract/proposal.md) 的新 Proposed 边界收敛：Codex/Claude 分页、OpenCode/Cursor 明确完整回放，均以实际声明和实现为前提，不按厂商名推断能力；仅支持 resume 时明确无历史。失败、身份丢失、工作区不匹配均如实报告，不静默新建或切换模式。
- SDable 保留 Session/Turn/Provider 路由、目录和已读锚点、输入指纹、未决提交与队列、Action 回执、Definition Review/确认、交互决策及受管委派事实。
- 普通正文只有 Host 进程内投影。Agent 重放顺序不冒充本地治理顺序；重放不产生 Turn、工具执行或审批。
- 使用已有停写、备份、暂存验证与发布流程转换数据库。旧普通正文留在升级备份，正常读取不回退；不对正式用户数据执行本次开发验证。

## Impact
影响 agent-conversation、agent-subagents、storage-compatibility；接续 `consolidate-storage-and-unify-upgrades`，基线 `23c61e32cd7587ce7365f23bc46b962d7b6576f7`。本 Change 不扩大 ACP 特殊场景审计的实现范围，不引入原始协议日志库、跨 Agent/机器历史迁移或云同步。

## 已推广的展示范围

2026-10-09 已将本轮同步且落地的共享展示条款纳入 Current；已推广 delta 从本 Change 移除，其余内容继续 active。条款、来源与验证边界见 [current-promotion.md](current-promotion.md)；上文原提案和历史验证不因此成为全部完成结论。

## Review 条款转交（2026-10-16）

独立持久 Review 的确认与适用性条款转交 fix-definition-review-confirmation。本 Change 保留普通正文与治理事实的所有权划分，其余历史恢复范围不变；“新 Human 输入使旧方案失效”的旧规则不再由本 Change 规定。
