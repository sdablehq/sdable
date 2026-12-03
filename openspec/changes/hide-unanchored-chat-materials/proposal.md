## Why

聊天流末尾当前会显示没有可验证位置的治理材料、已处理交互和创建结果。Human 希望只在确定原位置时看到这些材料。

## What Changes

- 附加材料缺少可验证聊天位置时不进入聊天流。位置恢复后只在原位置出现一次。
- 会话级历史状态和重试保留。固定领域入口及当前操作继续依照各自现有契约。

## Capabilities

### Modified Capabilities

- `agent-conversation-presentation`: 聊天末尾只投影会话状态和当前控制，不作为未定位历史入口。

## Impact

影响普通讨论与只读讨论的展示。不修改 Provider 原始历史、持久记录或锚点验证规则。
