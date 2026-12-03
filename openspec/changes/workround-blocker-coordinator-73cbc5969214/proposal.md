# WorkRound blocker 决定后由 Coordinator 恢复推进

## Why

旧 Session HumanBlocker 与 Coordinator 的 WorkRound blocker 有独立的存储和读取入口。运行页读取 Session 交互，因而遗漏 Coordinator 已保存的待决事项。来源 Session 顶部的全宽卡片脱离聊天阅读区，看板和 Rail 也缺少让 Human 判断问题的事项标题。

## What Changes

- 将当前轮次 Human blocker 和处理、忽略决定交给 Coordinator，按身份保存与结算，移除该 blocker 的处理并继续。
- 区分等待人工和人工暂停。当前轮次全部 blocker 有决定后，Coordinator 按既有准入和 Turn 释放事实推进。重启仍遵守既有默认暂停。
- 复用事项标题、阻塞说明和人工动作三个字段，明确 Agent 应报告的事实。
- 从同一当前待决记录生成看板与 Rail 摘要，提供原事项导航，在 Change 详情卡的运行页提供处理。聊天只在可定位的原报告处展示 pill。
- 删除旧 Session HumanBlocker 及其开发期持久记录。普通 Session 交互、托管名额、Ready、Review、Accept 和其他暂停规则沿各自既有入口工作。

## Capabilities

### Modified Capabilities

- `managed-execution`: WorkRound 的 blocker 决议、恢复与 Session 交互边界。
- `agent-conversation-presentation` 与 `agent-conversation` 涵盖看板、Rail、Runtime、来源 Session 和普通交互边界。
- `storage-compatibility` 涵盖旧 Session 事项及接管副本的开发期清理。

## Impact

持久化按 [storage-compatibility Current](../../specs/storage-compatibility/spec.md) 登记 Project SQLite 开发期相邻清理。旧 Session HumanBlocker 与其曾迁入 WorkRound 的副本均退役；旧数据不再接管为新事项、生成历史卡片或触发接续。真实 WorkRound 记录、其他 Session 交互与正常开发期备份按各自合约保留。

与 [领域读取方案](../scope-domain-projections/design.md) 批次二共同验证。该 delta 对应既有 Draft 方向；不改变产品内 Draft 生命周期，不声明已应用或接受。
