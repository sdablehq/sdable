## Why

独立 Reviewer 已按冻结承诺检查实际代码和关联路径。目前的职责还需要明确判断方案是否修在能统一保证行为的责任边界，以及新增复杂度是否有契约依据。

## What Changes

- 扩展现有独立 Codebase 复核，在正式理由中提供责任边界与简洁性的判断和依据。
- 通过既有 Codebase 结论交付有依据的返工。必要材料缺失时保留实际未知和继续条件，沿用未完成复核处理。

## Capabilities

### Modified Capabilities

- `acceptance-evidence/review` 承接原 `trusted-evidence-candidate-gate` 的有界检查。以新增条款扩展独立 Reviewer 的有界代码检查职责。

## Impact

独立 Reviewer 的现有策略和正式理由。新轮次使用当前策略，已完成结果按现有精确输入适用性规则读取和复用。正式工具、持久结构及 Ready 判定继续使用现有合约。

交互缺陷的正式结论须说明用户操作、生产者可达条件与可见后果，包括受支持的失败恢复。
