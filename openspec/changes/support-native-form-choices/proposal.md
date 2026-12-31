# 已协商的原生表单可多选并展示初值

## Why

Agent 提问时常同时给出可多选的项目和推荐值。当前原生回调会因 items 或 default 拒绝整张表单，用户看不到问题。

## What Changes

- 在原生表单中选择多项，按原选项值返回字符串数组。
- 文本与数字初值可修改，选择题标出建议。回答仍需用户明确提交。
- 保持持久工具的平面字段契约、敏感信息限制和原请求失效规则。

## Impact

仅涉及 agent-collaboration/session-interactions 的 ACP 表单和现有桌面弹窗。沿用 Rust 表单验证、请求所有权和界面草稿，无新增依赖或存储迁移。参考 stablyai/orca 9cd269192b8e1b326e2f6ddffd0958e509ffcf59 的 acp-form-field-choices 与 acp-form-elicitation 行为，独立实现。
