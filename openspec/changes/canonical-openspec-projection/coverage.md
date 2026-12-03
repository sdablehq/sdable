# Scenario coverage

Status: Proposed implementation prerequisite; Current `behavior-catalog` delta is owned by this Change.

The complete native Definition result remains owned by active Change `adopt-latest-openspec-plan`. This Change supplies the Current Spec projection boundary and its `behavior-catalog` Scenarios.

| Owner Scenario | Required prerequisite evidence |
| --- | --- |
| `behavior-catalog` / 检查包含多个 Requirement 和 Scenario 的 Spec | Official Current Spec JSON preserves names, normalized text and raw source |
| `behavior-catalog` / Spec 文件内容在两次检查之间变化 | Fresh-read digest checks invalidate the old projection; cache reuse verifies source/context before returning |
| `behavior-catalog` / Current Spec 语义 runtime 不可用 | Missing managed runtime or Node configuration returns its diagnostic. A configured path is invoked directly and a failed process or CLI returns its own failure without Markdown/global fallback |
| Native `spec-driven` plan accepted as complete result | Official `2.1.1` Current/complete Spec projection with names, normalized text and raw source |
| Stable plan consumed at its owning boundary | Immutable snapshot cache keyed by source digest and CLI/parser version |
| New materials rejected by native tooling | Runtime/protocol failure remains distinct from content rejection |

Evidence boundary: runtime upgrade, full Definition versioning and Current promotion remain separate.
