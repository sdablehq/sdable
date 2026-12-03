## 1. Projection contract

- [x] 1.1 Record the hard prerequisite: upgrade the managed OpenSpec runtime to `2.1.1` whose package declares Node `>=22.20.0` or an accepted standalone artifact; verify the JSON contract matrix.
- [x] 1.2 Define one official JSON projection model for Current Specs and complete-result Specs with Requirement/Scenario names and explicit unsupported-shape failures.
- [x] 1.3 Implement Current Spec JSON reading and immutable snapshot caching through the managed command gateway; verify source, schema/config and CLI/parser version keying.
- [x] 1.4 Migrate Core, Host and quality Current Spec consumers to the shared projection while retaining only file inventory and raw display snapshots outside semantics.
- [x] 1.5 Delete the Rust Markdown Requirement parser and quality `parseScenarios`; verify no second semantic producer remains.

## 2. Verification

- [ ] 2.1 Verify Current/complete-result identity preservation, normalized text versus raw source, runtime-unavailable failure and stale cache rejection with targeted tests.
- [x] 2.2 Reconcile active Change `adopt-latest-openspec-plan`, run OpenSpec strict, targeted Core/Host/quality checks and source-size/diff checks; record untested full-version Definition behavior.
