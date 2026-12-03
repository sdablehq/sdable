# Verification

Date: 2026-11-23

## Contract stage

The first independent contract CR failed. Implementation was suspended before
the findings could be treated as Wave 4 delivery. The amended contract now
fixes OpenSpec source values, isolated user-schema behavior, model declaration
and failure ownership, canonical digest framing, external schema material
scope and the unbound Agent snapshot boundary.

The second independent contract CR confirmed those decisions and found four
remaining boundaries: native bootstrap versus the Sdable config writer,
supported schema links, the external schema's owning Git material, and material
migration ownership. The contract now scopes the writer to Sdable commands,
aligns link identity with OpenSpec projection, keeps external schemas as Project
Git material with no parallel body, and declares active material migration a
separate future Change rather than a Wave 4 hidden step.

The fourth independent contract CR passed over cumulative commit
`843420046`. No frozen-contract violations or new architecture requirements
remain. Implementation may proceed against the frozen contract.

## Verified OpenSpec behavior

- `openspec config` currently supports global scope only and owns
  `profile`/`workflows`.
- `openspec init --profile` accepts `core` or `custom`.
- the `core` profile is `propose`, `explore`, `apply`, `update`, `sync`,
  `archive`.
- Project default schema is `schema: <name>` in the active
  `openspec/config.yaml` or `config.yml`.
- schema resolution order is project, user, package.
- managed isolated XDG/data roots make that user location invisible, so a user
  schema is neither a fallback nor an observed managed shadow;
- Change `.openspec.yaml` stores only the schema name and ignores unknown keys.
- `openspec new change --schema <name>` selects the schema explicitly.
- `schema which --json` reports `source` as `package` for the managed built-in
  schema and `project` for a project-local schema; it does not report a schema
  version.
- an `openspec/schemas/<name>` directory symlink resolves with
  `source: project`; OpenSpec validates a template symlink inside the canonical
  `templates/` directory and rejects one that escapes it.
- a `schema.yaml` symlink to `schema-source.yaml` inside the same schema root is
  read successfully and `schema validate` reports `valid: true`.
- native `schema init --default` creates a project schema and writes the active
  Project config directly. Wave 4 therefore treats it as unmanaged material,
  not as an already verified Sdable selection.

## CLI probe record

Each probe used a fresh `/tmp/sdable-wave4-*-<pid>/project` with isolated
`HOME`, `XDG_CONFIG_HOME`, `XDG_DATA_HOME` and `XDG_CACHE_HOME`, and the managed
CLI at `apps/desktop/.runtime/openspec/package/bin/openspec.js`.

| Probe | Command | Observed |
| --- | --- | --- |
| project root directory link | `schema which link-schema --json` | `source: project`; path is the project schema entry |
| linked schema validates | `schema validate link-schema --json` | `valid: true`, `issues: []` |
| linked template inside `templates/` | `schema validate link-schema --json` | `valid: true`, `issues: []` |
| linked template outside `templates/` | `schema validate link-schema --json` | exit 1; issue says the template points outside the schema templates directory |
| linked `schema.yaml` inside schema root | `schema validate link-schema --json` | `valid: true`, `issues: []` |
| native default config write | `schema init native-default --description 'Native default probe' --artifacts proposal --default --json` | `created: true`, `setAsDefault: true`; `openspec/config.yaml` becomes `schema: native-default` |

## Runtime smoke

An isolated temporary Project was initialized with an existing user-global
`custom` profile:

- `init --tools none --profile core --no-animation .` succeeded;
- `schema which spec-driven --json` reported `source: package`, no shadows;
- `new change contract-probe --schema spec-driven --json` returned the exact
  Project root and schema;
- `.openspec.yaml` contained only `schema` and `created`;
- `openspec/config.yaml` retained `schema: spec-driven`;
- the global `custom` profile file remained byte-equivalent in meaning and was
  not used by the managed invocation.

## Implementation stage

The candidate implementation uses the frozen asset path and source values:

- `apps/desktop/resources/sdable-governance/sdable-schema-v1`
- `source: package` for `spec-driven` and `sdable-schema-v1`
- `source: project` for a project-local external schema

Focused evidence:

| Check | Result |
| --- | --- |
| `cargo test -p sdable-core openspec --lib` | 50 passed |
| `tsc -b apps/desktop/tsconfig.app.json apps/desktop/tsconfig.node.json tooling/build/tsconfig.node.json` | passed |
| `vitest ... quality/cases/contracts/openspec-bundle.vitest.test.ts` | 8 passed |
| `vitest --project apps/desktop-browser ... useProjectEntryProjectActions.browser.vitest.test.tsx` | 19 passed |
| `vitest --project quality-ui ... project-opening.page.vitest.test.ts` | 21 passed |
| `application-build-context.ts run cargo check -p sdable-desktop` | passed |
| `openspec validate add-sdable-governance-package --strict --no-interactive --json` | `valid: true`, no issues |
| `openspec schema validate sdable-schema-v1 --json` | `valid: true`, no issues |
| managed OpenSpec staging | schema digest `sha256:ca1186489e99ab5f039a4970cff0a39802d463399a8a3b95b86f474b6cbe70f7`; second run cache hit |
| managed CLI archive probe | `.sdable-governance.yaml` moved with the archived Change |

The independent implementation CR found and the revised candidate now covers:

- Project settings content cannot replace an ordinary Board when settings are
  closed;
- existing pins are never overwritten by duplicate create or legacy bind;
- archived recovery verifies the archived sidecar;
- Change names are validated before binding writes;
- linked `openspec/` and `schema` roots cannot escape their Project/package;
- new Project intake requires an explicit schema choice, while existing
  initialization resolves its current schema through the Host.

The focused Core tests cover package, pure and external selection; Project
config preservation through `config.yml`; same-name project shadowing; exact
pin creation and retry recovery; content tampering; archived sidecar recovery;
upgrade retaining the old pin; contained and escaping schema links; path
traversal rejection; and explicit legacy binding.

Not yet verified:

- full packaged-app/DMG output;
- native visual inspection of the new Project intake and Project settings
  controls;
- legacy binding is verified at the Core/Host command boundary; Wave 4 has no
  discoverable UI consumer for it;
- final independent implementation re-review.

The final incremental implementation CR passed on cumulative commit
`cec922c09` with no findings after the archive test bypass was removed.
