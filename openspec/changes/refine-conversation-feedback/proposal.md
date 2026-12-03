# 简化会话反馈并保留完整对话

## Why

目标 Session 的普通 Agent 正文实际完整，但恢复后的独立治理记录被全部置顶、重复展开，造成早期 Turn 正文缺失的阅读误判。另有受控复现的历史读取竞态，作为独立缺陷保留。共享执行内容同时绘制依赖图和步骤列表，完成文字重复；选择问题面板的局部样式清除外边框。Human 提供 Codex 的问题面板和回答气泡作为展示参考。

## What Changes

- 在现有历史读取边界修复受控复现的请求竞态，并按 Core 已保存的可验证身份恢复问答位置、消除治理记录错位置顶；不重写正式历史或用治理材料补造 Agent 正文。
- 问题面板保留完整圆角细边框；回答以共享用户气泡展示问题与答案，恢复时仅根据可验证身份将治理事实放回原位置；无法定位的记录在末尾独立折叠入口保持可读。
- 执行进度简化由既有 `unify-domain-content-rendering` delta 唯一承载；本文不另设平行进度合约。

## Impact

受影响 Current：agent-conversation、agent-conversation-presentation、agent-activity-presentation、application-visual-system、change-workspace-presentation。相关 active Change：delegate-conversation-history-to-agents、separate-agent-input-context、unify-domain-content-rendering、unify-application-visual-system。保留各自 Provider、Host/Core 和 Human 权威；不推广 Current，不推断 Definition 确认或 Accept。
