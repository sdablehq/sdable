## Why
现场短号 5d98c36e8 已被 Git 唯一解析，但 Evidence 直接把输入交给严格读取器，格式错误以 90901 进入 Human 故障通知。

## What Changes
- 工具公布完整提交号格式，在 Rust 参数入口识别格式错误，向 Agent 返回具体字段和修正提示。

## Impact
涉及 acceptance-evidence/observations 的代码引用输入。复用 MCP 纯拒绝投影和现有 Git 身份校验。