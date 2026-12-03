# Verification

Date: 2026-11-22

## Implemented boundary

- Current Specs read Requirement/Scenario names and normalized text only from
  managed OpenSpec `2.1.1` `show --type spec --json`.
- The Current `behavior-catalog` delta now owns that JSON/Node dependency;
  active `adopt-latest-openspec-plan` remains the complete-result owner.
- Change deltas use the same official Requirement/Scenario DTO.
- `OpenSpecCatalog::inventory` retains paths, titles, physical digests and raw
  source without semantic interpretation.
- Projection cache is bounded and process-local; its key includes CLI identity,
  parser contract version, Spec identity, source digest and project
  schema/config digest. The complete Spec-ID/source inventory is checked again
  before a catalog is published.
- Projection context now follows OpenSpec-supported schema directory symlinks,
  hashes their target content under the logical schema path and rejects
  directory cycles. File and config symlinks are included rather than silently
  omitted from the cache key.
- Quality path probing distinguishes absence from ELOOP/permission failures, so
  a self-referential schema/config path cannot be treated as absent.
- Rust and quality discovery both cover nested capability paths, ignore dot
  entries and root-level `specs/spec.md`, and do not follow directory links.
  A project-contained `spec.md` file link remains readable.
- Quality validates the official JSON envelope at runtime instead of trusting a
  TypeScript cast, and immutable cached results are deeply frozen.
- Quality resolves the runtime through the shared material descriptor/env
  resolver, so setup, projection and the CLI contract test cannot select
  different managed runtimes.
- Staging, bundle checks, quality setup/projection and packaged-app checks now
  consume one shared manifest/runtime verifier. Frozen run selection treats
  `openspec-runtime` as a runner-level projection prerequisite because Current
  Scenario reconstruction is required even when a selected definition does not
  declare that owner.
- Frozen runtime resolution requires the frozen `openspec-runtime` descriptor
  and rejects explicit or fallback paths outside the frozen material root; it
  resolves descriptor-relative paths from that frozen root and cannot reopen
  the live checkout runtime.
- Quality command failures retain parsed CLI `status`/issue payloads in a typed
  command error instead of collapsing them into a generic exit-code failure.
- Scenario semantic text excludes the source Markdown heading while inventory
  retains the complete raw source for display.
- `definition_materials` derives Spec impacts from the official projection;
  raw inventory is used only for exact material documents.
- Rust `parse_requirements` and quality `parseScenarios` are absent.

## Executed checks

| Check | Result |
| --- | --- |
| `cargo check -p sdable-core` | passed |
| `cargo test -p sdable-core openspec:: --lib --offline` | 44 passed |
| `commands::definition_materials::committed_specs::tests` | 5 passed |
| `commands::definition_revision::definition_projection_target::tests` | 15 passed |
| `commands::session_context_materials::operation_tests` | 1 passed; 1 existing failure reproduced unchanged at base `c0749275e` |
| Host targeted tests with generated app context | 18 passed; one known unrelated material-basis assertion remains |
| `node --experimental-strip-types quality/test-catalog.ts` | passed |
| `node --experimental-strip-types quality/catalog-preflight.ts` | passed |
| `vitest openspec-bundle.vitest.test.ts` | 7 passed |
| Focused strict `tsc` for changed quality projection files | passed |
| Nested capability projection smoke | passed |
| Full `node quality/typecheck.ts` / `quality/tsconfig.node.json` | blocked by missing workspace package links in this checkout; focused projection typecheck and execution passed |
| Current Spec projection versus previous Catalog basis | 3368 Scenarios; identical Catalog status distribution |
| `manage-openspec-runtime` strict validation | passed |
| `canonical-openspec-projection` strict validation | passed |
| Parser residue and `git diff --check` | clean |

## Evidence boundary

- The complete-result consumer and full native Definition versioning remain
  owned by active Change `adopt-latest-openspec-plan`; this slice supplies the
  shared decoder contract but does not claim that owner Change is complete.
- That owner Change must still align the Definition writer's whole-`specs/`
  replacement set with its observed/recovery material, and enable nested
  capability write validation. This prerequisite Change does not claim those
  write-side behaviors.
- Task `2.1` remains open: the fresh-read source race and Current identity are
  covered, while warm-cache inventory invalidation and complete-result
  acceptance evidence remain with the owner Change. No broader test matrix was
  added for this prerequisite slice.
- The quality runner uses the same pinned runtime and isolation semantics for
  its standalone Catalog tooling; product command execution remains behind
  `OpenSpecGateway`.
- The reproduced Session context failure is not caused by this slice: it also
  fails at the untouched base checkout.
