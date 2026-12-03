# Scenario coverage

| Proposed Requirement / Scenario | 验证 owner |
| --- | --- |
| Composer 展示当前图片附件 / 添加或移除图片草稿 | `quality/cases/preview/composer-submission.spec.ts`：真实 Composer/runtime 图片解码、移除和 URL 释放 |
| Composer 展示当前图片附件 / 未接纳或队列编辑恢复图片 | composer 浏览器回归：未接纳恢复、完成附件恢复、只发送一次；既有 session queue 编辑用例 |
| 输入图片随原消息结构化投影 / 普通提交及引导显示完整图片输入 | `agent_input`、`steering` owner 邻近 Rust 测试，实际输入投影 |
| 输入图片随原消息结构化投影 / 回放保留已返回图片及来源边界 | `acp_history_replay` 与 `input_replay`：typed image、Provider 明确声明的内嵌图片标记、帧前后、空正文、缺失内容、身份拒绝 |
| 用户消息展示真实图片并隔离加载失败 / 图片输入发送后及历史重载 | composer 浏览器用例：Host 事件 → AssistantThread → SDK → img；缓存图源更新 |
| 用户消息展示真实图片并隔离加载失败 / 图片无法加载与后续恢复 | 浏览器坏图片、刷新、修复图片来源与全局 error 计数 |

| 输入图片随原消息结构化投影 / Codex 内嵌图片跨重启回放 | 连接器邻近转换测试、实际 response-item 解析测试，以及 `input_images_live_tests` 的真实 Codex 发送、识图、重启和 Host 投影；`change-b8b6fbfd1d4e` 扩展的标记映射由 `codex_user_history`、`input_replay` 测试及该 live 路径共同覆盖 |

Current Scenario coverage 单独执行。浏览器 fixture 与协议单元测试不能代替真实 Provider、原生 App 或 Human Accept；实际命令、结果及限制在 verification.md 记录。
