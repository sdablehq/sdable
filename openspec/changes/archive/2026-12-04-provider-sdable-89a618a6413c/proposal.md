## Why
Sdable 要把本次提交适用的内置指令交给 Agent，并让用户在回放中看到自己的原文。TurnSupplement 是 Codex 和 Claude Code 的一种交付手段。把它作为公共准入条件，会使 Cursor 在可以通过文本块交付时仍被拒绝。因此从公共层退役这项能力判断，由各 Provider 选择其公开接口。

## What Changes
公共层负责输入来源和提交身份，Provider 负责编码及回放。四个已连接 Agent 各在原生桌面 App 验收首次发送与回放。

## Capabilities
### Modified Capabilities
- agent-collaboration/turn-admission
- agent-collaboration/session-history

## Impact
涉及 Core 输入、Host 派发、四个 Provider 及已有聊天记录投影。