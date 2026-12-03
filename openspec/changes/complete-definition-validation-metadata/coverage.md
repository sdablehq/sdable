# Scenario coverage

| Scenario | Evidence |
| --- | --- |
| Existing Change directory lacks validation metadata | Passed: authenticated native Host MCP returned a registration receipt for the exact saved request; an independent database read verified the pending proposal, and both worktrees remained unchanged. |
| Definition 材料或验证失败 (Current) | Passed in the same probe: a changed delta with a missing Scenario returned structured issues and registered no interaction; the valid request then registered once and replayed the same result. |

## Reproduction

- Exact material: `28d3aebcdca5c7a1557f206f70a45e360be94f42`, Change directory `change-ef4ca48d7afa`.
- Original request SHA-256: `f6f1f1c81c2a9928d92ee0e93d65e060bbbdbbb54b07fe74c9dd84a12185bcc9`. The request remains outside the repository.
- On the isolated exact tree, the original Rust metadata read returned `NotFound` with errno 2. Creating only `schema: spec-driven` as metadata let the unchanged documents pass the bundled strict validator. The Rust comparison also preserved an existing goal while applying `skip_specs`.
- The Proposed Scenario uses the opt-in `definition-command-probe --revision-metadata` case. It reads the exact commit, directory name and request from the `SDABLE_REVISION_PROBE_*` environment variables; it imports no production project or session database.
- The generated Current Scenario coverage matrix retains the material failure and dirty source bindings to `core` and `definition-review`. This Proposed Scenario is tracked here until Current promotion.

## Executed native observation

Built the existing `definition-command-probe` target with `definition-command-test-support` and executed `--revision-metadata` on macOS. The real authenticated Host bridge returned `isError: false`, `awaitingHumanConfirmation`, and proposal revision 2. Independent reads found one Authority command receipt and one interaction, with the original documents and material commit. Same-invocation replay returned the same interaction. The frozen Definition was unchanged. Neither the source nor the execution worktree was modified. No live project, external Provider, desktop window, Human confirmation, or Accept was exercised.

The Change passed bundled OpenSpec strict validation. The baseline errno was reproduced at the Rust writer boundary; it was not replayed through the unfixed native application.
