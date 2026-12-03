## ADDED Requirements

### Requirement: Definition validation completes missing OpenSpec metadata in isolation

When validating complete Definition documents in the isolated worktree bound to the prepared commit, the Host SHALL initialize absent per-Change OpenSpec metadata for an existing Change directory using the supported Definition schema. This metadata SHALL be limited to the isolated worktree until the existing Human confirmation and projection rules apply. The Host SHALL preserve existing metadata subject to the existing document validation rules, and SHALL retain real metadata read and write failures. Completing metadata SHALL NOT bypass strict validation or grant confirmation.

#### Scenario: Existing Change directory lacks validation metadata

- **WHEN** the exact prepared commit has the target Change directory without `.openspec.yaml`, and the revision supplies complete valid documents
- **THEN** the Host SHALL complete metadata in the isolated worktree, run strict validation and register the exact proposal with a success receipt
- **AND** the source and execution worktrees SHALL remain unchanged, and the registered proposal SHALL await dedicated Human confirmation
