# Wave 1 verification

Scope: Core first-party OpenSpec command execution and its manifest-bound
runtime identity. The staged package upgrade is owned by
`upgrade-managed-openspec-runtime`; external download, canonical projection,
Project schema and the Agent-facing project-local snapshot remain separate.

## Implementation evidence

- Wave 1-3 owner/seam/invariant and CR stop rules are frozen in
  `docs/construction/c1-openspec-architecture-contract.md`; the historical
  review batch and its closed dispositions are recorded there rather than
  remaining an open-ended finding list.
- Root-cause convergence review:
  - runtime identity and layout have one Core implementation plus one shared
    TypeScript implementation for build/quality callers; Host snapshot
    ownership is the manifest digest itself;
  - generic Node discovery is executable/version observation only; OpenSpec
    readiness and actual execution own the manifest floor;
  - all JSON command roots are checked by the gateway, while the non-JSON
    `init` effect is bounded by CLI context before and after;
  - archive output is constrained to a direct non-link archive child rather
    than merely any directory below the worktree.
- Added `crates/sdable-core/src/openspec/gateway.rs` as the single typed command gateway. It reads `openspec-bundle.json`, validates the OpenSpec package identity and safe relative `cliEntry`, and carries the manifest package/version in command diagnostics.
- Resource, Node and CLI paths must be absolute. The manifest entry must stay below the exact `openspec/package` component, and the canonical CLI must remain inside the canonical package root, including through symlink resolution.
- Migrated first-party process construction in `openspec.rs`, `catalog_runtime.rs`, `change_materialization.rs`, `change_operations.rs`, and `filesystem.rs`.
- A source scan found `Command::new` under `crates/sdable-core/src/openspec` only in the gateway implementation.
- Gateway tests cover manifest-derived CLI selection, explicit absolute Node selection, isolated XDG/APPDATA/HOME/data paths, malformed hostile global config and PATH shim exclusion, unsafe environment removal, unavailable-runtime rejection, raw status/stdout/stderr, and unchanged strict-validation JSON decoding.
- Unix child PATH is limited to the selected Node directory plus OS-owned `/usr/bin` and `/bin`; this supports Node shims without inheriting a user-controlled PATH.
- Executable and CLI selection are explicit Node + manifest paths; PATH is not consulted to choose either, so a global `openspec` shim cannot replace the gateway runtime.
- Runtime identity now comes from the same manifest fields used by staging,
  readiness and the gateway. The shared gateway JSON boundary rejects a
  reported root that differs from the requested Project or managed worktree;
  initialization checks CLI-resolved context before and after its non-JSON
  `init` effect.
- Core and TypeScript consumers apply the same manifest field contract:
  canonical lowercase SHA-256 digests, minimum integrity shape, exact
  `openspec/package` CLI containment and the same strict Node floor grammar. The
  shared Core verifier resolves and contains the CLI before hashing it, so the
  Agent snapshot cannot expose a link outside the package.
- The Core runtime verifier now parses `package/package.json` and requires its
  package, version and Node engine to agree with the manifest; the gateway also
  requires the canonical CLI to stay inside `openspec/package`.
- The archive result is checked against the exact worktree root before its
  archive payload is consumed, and its canonical path must be a direct,
  non-link child of `openspec/changes/archive` matching `archivedAs`.
- Generic Node readiness is now executable-only. The OpenSpec projection
  reapplies the manifest Node floor, while every actual gateway execution
  reprobes the selected executable. Persisted `supported` is not execution
  authority. Automatic post-floor selection reuses the shared
  newest-compatible-candidate rule.
- Managed Agent snapshots use the manifest digest itself as their ownership
  identity and delegate package/CLI/tree verification to the shared Core
  verifier; a damaged copied CLI or dependency tree does not return as a cache
  hit.
- Staging removes the sibling flat `@fission-ai/openspec` package and npm
  package-manager `.bin` links after materializing the canonical nested package;
  Core and TypeScript verifiers reject even dangling flat-package or `.bin`
  links if they reappear.
- The largest touched behavior file is `change_operations.rs` at 798 physical lines; no touched behavior file reaches the 900-line structural guard.

## Commands

| Command | Result |
| --- | --- |
| `cargo test -p sdable-core openspec:: --lib --offline` | 44 passed, 0 failed |
| `cargo check -p sdable-desktop` with generated app context | passed |
| `cargo test -p sdable-desktop managed_tools::tests::openspec_injection... --lib` | passed |
| `cargo test -p sdable-desktop commands::execution_readiness:: --lib -- --test-threads=1` | 3 passed, 0 failed |
| `cargo test -p sdable-desktop installed_openspec_runs_in_clean_workspace_without_project_setup --lib -- --ignored` | passed with staged nested runtime |
| `rustfmt --edition 2024 ...` on the ten touched Rust files | Passed |
| `rustfmt --edition 2024 --check ...` on the same files | Passed |
| `git diff --check` | Passed |
| Bundled OpenSpec `validate manage-openspec-runtime --strict --json --no-interactive` | 1/1 valid, 0 issues |
| `node quality/run-test-plan.ts coverage` | Blocked before execution: worktree package links cannot resolve `@sdable/build-tools` |
| `cargo test -p sdable-desktop --lib commands::acceptance_preflight::tests` with generated app context | 18 passed, 1 known unrelated failure: a material preflight assertion expected `candidateIdentityOrMaterial` but observed `gitMaterialChanged` |

## Not verified

- Host/native adverse-state execution and native Agent invocation of the managed snapshot.
- Host preflight positive OpenSpec execution with an explicitly configured Node runtime and packaged resource manifest.
- Scenario coverage generation in this checkout; the command could not import its ignored dependency set.
- Packaging resources, external runtime installation or upgrade, and OpenSpec 2.x compatibility.
- Full Catalog, full Core/Host suites, production build, Human Accept, merge, or release.
