## Why

Sdable currently consumes official JSON for Change deltas but parses Current Spec Requirement Markdown with a second local reader. The two paths use different syntax, identity and error semantics; the local reader drops Requirement and Scenario names and can disagree with OpenSpec on valid documents.

## What Changes

- Implement the canonical Official JSON projection required by active Change `adopt-latest-openspec-plan`; this Change owns the Current `behavior-catalog` read boundary.
- Make official OpenSpec JSON the sole semantic projection for Current Specs and complete-result Specs.
- Preserve Requirement name, text, Scenario name, raw scenario content and capability identity.
- Treat Change delta JSON only as authoring diagnostics; it does not become a second external acceptance authority.
- Keep filesystem scanning only for inventory, titles, paths and digests; retire the Rust and quality semantic Markdown parsers.
- Record the OpenSpec `2.1.1` runtime upgrade as a hard prerequisite.

## Capabilities

### Modified Capabilities

- `behavior-catalog`: Current Specs are projected from managed Official JSON, while physical inventory remains non-semantic.

## Impact

Affected code is expected in `crates/sdable-core/src/openspec`, Core catalog consumers, Host project semantics and session material reads, plus `quality/spec-scenarios.ts` and its Catalog/coverage consumers. Existing `adopt-latest-openspec-plan` remains the owner of full-version Definition behavior.
