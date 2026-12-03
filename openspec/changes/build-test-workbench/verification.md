# Verification record

## init integration and batch repair — 2026-09-28

This is the current engineering closeout for the batch. The 2026-09-27 closeout below is a historical source/material snapshot, not evidence for the merged source. Incoming local `init` is frozen at `26b6fa8ed5d37d4caa5a947bc2c1b21594554af6`; the prior workbench tip is `b6d0b86f3d8d334abd128a2ded112bb025bc4350`. The original checkout remains untouched.

| Root cause | Consolidated repair and proof boundary |
| --- | --- |
| Obsolete fixture contracts | Default App exit fixture now reports ready startup preparation; custom Agent configuration includes CAS revision and complete Host return values; detail fixture imports production global tokens. |
| Obsolete activity / responsive assertions | Standalone activity and grouped activity are tested separately; Agent tabs retain one row and keyboard reachability through horizontal scrolling. |
| Spec overlap after lifecycle and UI changes | Complete Proposed MODIFIED Requirements reconcile mutually exclusive Composer actions, canonical Runtime transitions and Core cleanup steps. No Current text is edited or promoted. Browser success proves the reconciled Proposed scenarios, not the contradictory old clauses. |
| Duplicate Cargo build under a shared target lock | Build publication now reuses the Runner-injected frozen writer helper while retaining the existing writer lease. A controlled real Cargo-lock probe blocked the old path for 6.34 seconds versus 0.11 seconds without contention and completed after release; the historical 60-second timeout lacks phase timing, so this is a reproduced blocking mechanism rather than proof of its only cause. |
| Incoming init tests outside the new boundary | New Rust, Node, Swift and browser cases are moved into quality; the single Authority v3 fixture is byte-identical to init's historical SQL; build optimization and formal artifact checks are both retained. |

Historical authority evidence: `96074ca2` introduced simultaneous Composer actions on 2026-09-23; later `b60b77cb` that day replaced them with input-dependent mutual exclusion. `748774de9` promoted both clauses without reconciliation. `bc67bdbf` made running state a projection of Session Turns, removing starting/continuing. Cleanup's current durable steps derive from `aa6ed30c` and the Materials addition in `88e07e9a`; the UI appends only final result publication. Restoring the superseded protocols to satisfy old assertions would create a second lifecycle owner.

Focused merge checks passed: 14 build/cache/packaging cases; Agent contracts 14, native channel 8, recovery browser 8; the writer-helper regression 1 and its containing file 6. Quality boundary: 2,831 files / 194 private Rust assembly points; source size and 88 writer boundaries pass. Current Catalog binding tests: 11/11. These checks preceded the final batch freeze; final execution is recorded below.


### Consolidated execution and bounded follow-ups

Run `2026-09-28T01-35-23-204Z-3acb4ec2` completed all 31 selected Definitions: the complete 28-Definition fast scope plus Preview browser, Session runtime and Preview runtime. Material digest: `ae187d7b8af4d6df518fa74ca15551ff5b7f317240095071e683e34bd75f37be`. It retains its **failed** outcome: 2,117 passed, 3 failed, 2 timed-out and 36 framework-skipped atomic facts. The time-out count includes the browser command-step fact as well as its timed-out leaf; it is not two independent browser failures. No environment limitation was reported for this selected scope. All 3,871 events and the final summary passed their schemas, contiguous sequence, Run identity and terminal-outcome checks. Allure generated successfully.

The full browser scan reported 466/468 passing leaves. Four execution issues remained in the first frozen batch: the newly imported release test named a pre-migration fixture path; a startup source contract named the old preparation function; the repaired activity fixture incorrectly removed the existing tool status; and the settings switching fixture omitted the newly required App runtime availability fact. They were corrected together. Subsequent edits changed only five test files plus documentation; a comparison against frozen source confirmed no product-code drift.

- The two affected Node files passed **13/13** (`init-batch-node-followup.log`).
- The two affected browser files passed **17/17**, workers=2 and retries=0 (`init-batch-browser-followup.json`). This is a bounded follow-up, not a rewritten successful 468-case Run.
- The browser Definition's later steps had not executed after its first failed step. Startup dialog and board-query browser checks both passed when completed separately (`init-batch-startup-dialog.log`, `init-batch-board-query.log`). The last startup-error fixture exposed an older missing Sass loader and obsolete shared-content locators. Its complete diagnostic/copy/clipboard-recovery/identity-reset regression then passed **1/1** (`startup-error-followup/final.log`); earlier failures are retained in the logs. It now uses the existing error-reporting and shared ExecutionContent contracts.
- The recording regression passed in the consolidated Run in **1,046 ms**, while Rust work was active. The isolated lock probe and helper regression establish the eliminated duplicate-build mechanism; they do not retrospectively attribute every millisecond of the historical time-out.
- Final strict OpenSpec validation passed **52/52**, Current Catalog bindings **11/11**, quality boundary **2,833 files / 194 Rust assembly points**, source-size policy and **88 writer boundaries**. The selected Agent input/history, runtime-discovery and Preview indicator non-live namespaces executed after migration. This is the declared selected scope, not a claim that every desktop test or ignored live test ran. Compiler warnings remain warnings, not failed test facts.

The original first-pass failures are preserved, and every affected final test plus each blocked later step was checked. This satisfies the scoped engineering commit check without rerunning the entire large collection for test-only corrections. It does **not** convert the historical full release Run to passed. Real Provider calls, native App acceptance, formal packaging and unavailable Provider/container scopes were not repeated in this batch; their earlier evidence and remaining limits stay separate. No Current promotion or Human Accept occurred.

Detailed local evidence is under `.test-results/integration/` and the retained Run directory. `init-batch-verification.json` records the derived audit summary; authoritative Run files remain unchanged. The original checkout still has only its pre-existing untracked visualization.

## Final closeout — 2026-09-27

This section is the previous delivery summary. Earlier failed and interrupted Runs below remain historical evidence; later success never changes their outcomes.

- Complete fast Run `2026-09-27T13-54-22-571Z-2a62ea74` passed 28/28 Definitions, with 1,245 passed atomic facts and 2 framework-declared skipped facts; limitations=[]. Material digest: `1a1e2d45ee1d54d865d5af9b4c4c94bbb7fba6175e1d35f43186e10fb74b827a`. Its summary and all 2,496 contiguous events passed schema, Run identity and terminal-outcome checks. Allure generated successfully and the actual workbench displays the ended 28/28 Run and report link.
- Fast wall time was 710,039 ms. Build/prepare/queue/execute/cleanup/report observations were 462,476 / 34,499 / 643,069 / 238,615 / 2,148 / 13,776 ms. These are aggregated phase observations, not additive wall-time components. Private Cargo targets require a fresh build; this run did not copy a previous target.
- Native Run `2026-09-27T13-29-41-974Z-baec2984` passed both selected Rust leaves: native Change/history restart readback and full native storage compatibility. The summary and all 374 contiguous events passed the same checks. Material digest: `bdc964b4a8b8434996a4833008777a78d4096ff98ca41c1e327b53c7b8af9d18`; limitations=[].
- The native history case completed a real Codex Turn, created exactly one Draft, restarted the isolated App, formally prepared the registered Project, and retained the same Draft revision, completed Turn identity, event identity/sequence, history version and event detail. Project preparation was ready and startupDiagnostics=[]. The full storage case preserved legacy sources, backup, event and command receipt through automatic application/Project upgrade and two startup readbacks, then created a new Draft through the real Agent tool gateway. It did not restart again after that new storage-case Draft; the separate history case proves post-Agent restart readback. Core fault-injection tests separately prove upgrade interruption/recovery; this native Run did not inject an upgrade interruption.
- Actual App cancellation and complete owned Cua/Node/Preview cleanup passed earlier in cancelled Run `2026-09-27T12-46-53-262Z-4561309a`. The cancelled outcome and interrupted leaf remain explicit; this is cleanup evidence, not a passed test Run.
- The only source edit after the final fast freeze was CSS wrapping for long result identifiers. The workbench was rebuilt and visually checked in the real in-app browser: labels wrap without overlapping their status. The final comparison below includes that CSS edit. Final documentation and task-checkbox changes receive documentation/Spec checks without rerunning the full test collection.
- Strict OpenSpec validation passed 48/48, Current Scenario coverage 11/11, writer ownership 88 boundaries, and the quality boundary 2,760 files / 188 private Rust assemblies. The latest official App packaging passed with source/package SHA-256 `01b1a2abaecd77c2dcb8160d468064ddeb3a210e5910e7bb54f3b14a1d0cde83`. Public OKF fields, real timestamp, index, links, source references and sensitive-data checks passed.

### Final same-material scheduling comparison

`source-size`, `styles`, `copy`, and `catalog` passed with workers=1 and workers=4. Both Runs have material digest `7f3f09c2caa894858bcebebaecda242023ab0eb2a7a4f3633cb3ee21ff1e436b`, 52 identical atomic identities/statuses/attempts/coverage associations, comparable=true and differences=[]. Their 82 / 79 events passed schema and sequence checks. Reports were disabled for both comparison Runs.

| Observation (ms) | workers=1 | workers=4 |
| --- | ---: | ---: |
| Run | 2026-09-27T14-06-26-708Z-d80238f3 | 2026-09-27T14-08-18-863Z-3d6bd323 |
| Wall | 111,834 | 103,310 |
| Build | 0 | 0 |
| Preparation | 36,742 | 32,053 |
| Resource wait | 840 | 0 |
| Execution | 74,247 | 71,713 |
| Cleanup | 96 | 106 |
| Report | 0 | 0 |

The 8,524 ms difference is one observation of four Definitions, not a stable or general acceleration claim. Raw final evidence: `.test-results/integration/final-verification-index.json`, `parallel-comparison-final.json` and `final-record-schema.log`.

### Compact issue record and remaining release boundary

| Issue / owning boundary | Resolution or retained limitation |
| --- | --- |
| Frozen Cargo cache retained paths to mutable outputs | Fixed at material freezing: create a fresh private target. A real two-crate regression and the final fast/native Runs exercise the repaired boundary. |
| Native resource startup, process ownership and restart admission | Canonical isolated App paths, registration before launch, complete identity cleanup, and formal Project preparation use existing owners. Native success and actual cancellation now pass. |
| Framework result adaptation and budget overrides | One Catalog/executor budget rule, explicit failed command-step facts, and receipt selection preserve real outcomes. Final fast and same-material comparison pass. |
| Twelve Preview failures | Reproduced on exact baseline source with current installed dependencies. They remain release blockers; historical dependency equivalence and product root causes are not claimed. |
| One additional preview-record timeout | Focused unchanged runs pass, but the original timeout is retained and its root cause remains unconfirmed. It is not marked fixed. |
| Claude, Cursor, OpenCode and container scope | Provider prerequisites remain unavailable; the absent container implementation remains unimplemented. None is counted as passed. |

Full Run `2026-09-27T11-47-23-436Z-9ac65fcb` remains failed: 49/49 completed, 2,329 passed / 16 failed / 40 skipped / 3 timed-out atomic facts. The engineering commit gate is satisfied by the final fast and affected checks; the full release gate is not satisfied. No Current promotion, merge, publication, Human Definition confirmation or Human Accept is inferred.

Further fixes should be collected in this compact issue record, grouped by root cause, and verified locally during implementation, followed by one consolidated gate after the batch settles. Do not rerun a large collection for each documentation or already-verified cosmetic edit.

## Basis and migration

- Baseline: `2756d022edcbafa6be915c4cc009dd52dd681b61`; isolated branch `codex/test-workbench`. Original checkout and unrelated visualization remain untouched.
- Initial Catalog conversion preserved 46 Definition identities and fast 27/full 46. Final catalog currently has 49 Definitions, fast 28/full 49: added the workbench regression group, an independent native storage-upgrade scope, and an explicitly unimplemented container scope. Plan intensity remains exactly fast/full.
- All executable test implementations are under `quality/`. Product Preview/Capture and migration resources retain their original owner; 188 Rust `cfg(test)` owner entries preserve private module access. One checksum-locked migration owner retains its exact original module path through a centrally registered, strictly checked test-only assembly file; that file contains no test body. Production automation grants and frontend imports are development-gated.
- Lexical baseline/current inventory found 1,169 original Rust test attributes, no removed test functions, and one new update-error regression before the three native wrapper tests were added. The inventory evidence is `.test-results/integration/rust-test-inventory.json`; it is a source inventory, not runtime proof.
- Cargo migration verification: Core 603 passed / 2 ignored; desktop 516 passed / 35 ignored. The added update-error regression passed separately. These runs precede final Runner integration and native wrappers.
- Initial Node migration run had 544 cases, 542 passed and two migration-related failures. Both affected suites were fixed and passed in the follow-up; this does not relabel the initial run as passed.

## Browser and repository editing

- Real Chrome browser, temporary real Git repository, actual workbench and Runner: changing the dedicated fixture expected exit code from 0 to 77 persisted to Catalog and produced a failed Definition/atomic result in Run `2026-09-27T07-26-06-415Z-7a4679a5`. Restoring 0 produced a passed Run `2026-09-27T07-27-33-865Z-d1295618`; the earlier failure remained readable.
- This proves the browser editing/execution loop in an isolated repository. It did not change an actual main-repository gate expectation.
- Catalog CAS/concurrent writers, schema/semantic rejection, source bounds, HTTP origin/host constraints, UTF-8 request chunking and workbench shutdown were verified by focused tests. Catalog final selection/coverage suite: 15/15 passed.
- The main workbench serves the real catalog and retained Run history at loopback port 4174. Its assets build under `.test-results/workbench`, separate from product `dist`.

## Runner and reporting

- Real Node, Playwright and nextest adapters retain framework leaf identities and attempts. Focused tests cover zero/malformed/duplicate receipts, framework-declared ignored tests, exact ignored-only Rust selections, historical material, environment bindings, intentional repeats, quotas, locks, timeout and process-group cancellation.
- Native cancellation inspection reproduced a detached child surviving root-group termination; the temporary child was cleaned. At that stage native process registration and cleanup remained an integration boundary; the later actual App cancellation is recorded below.
- Material includes source bytes, runtime snapshots, installed dependency bytes, tools and selected bundles. Private Git HEAD remains pinned while its index exactly matches the frozen source manifest. External installed executables are path/hash bindings; repository-local connector trees execute from the Run snapshot.
- Atomic Allure export retains missing/skipped/unimplemented/environment/failed states, refuses contradictory evidence and does not multiply leaves by coverage links. Focused atomic and historical reporter tests passed. One actual failed fast Run's summary and all 55 events passed their JSON Schemas; report generation succeeded without rewriting the failed Run outcome.

## Full fast integration findings

The following failed Runs are retained as failures, not replaced by later success:

- `2026-09-27T07-46-17-650Z-c3905f15`: three baseline unused declarations plus macOS budget sampling that confused free pages with reclaimable available memory. Removed only the dead declarations; available-memory sampling now uses macOS `memory_pressure -Q` / Linux `MemAvailable`, with conservative fallback.
- `2026-09-27T08-04-49-529Z-ffbfa2e5`: frozen Git index still referenced pre-migration paths. Fixed at the material/index boundary and tested for added/deleted paths.
- `2026-09-27T08-09-05-025Z-ef122afb`: stale writer inventory paths after migration. Updated the moved registrations and reviewed new writer owners; 86 writer boundaries and 9 policy regressions passed at that point.

## Baseline selector and error findings

- `session-runtime-live` used a nonexistent `deepseek_` prefix in the baseline. The actual ignored test is `stdio_mcp_host_bridges_tools_to_the_existing_tool_gateway`. Catalog now selects it and accurately classifies its Node stdio/TCP/Rust callback proof as mechanical protocol work; it makes no Provider call.
- The two old container selectors have no functions in baseline or current source. Their historical archived reports do not establish executable coverage today. `preview-container-live` is explicitly unimplemented; the two existing packaged browser/integration checks remain executable under the old `preview-runtime-live` identity.
- Existing model-discovery/startup ownership assertions and the draft-preparation fixture were updated to current production owners while retaining their assertion meaning.
- Two existing update rejection scopes were absent from the shared error Catalog and could panic. The separate `fix-update-error-identities` delta adds those identities without changing update admission, with a direct Rust conversion regression and the native scope inventory.

## Artifact and documentation boundary

- Frontend TypeScript and production Vite build passed. A release native binary built successfully; the binary and product web assets passed test-entry/automation marker checks. This is a source-built artifact check, not installed-release acceptance.
- Source size and directory boundaries passed. The single declarative Catalog has a centrally registered finite 32,000-line bound and is subject to schema, CAS and Current-coverage validation; behavioral files retain the 1,000-line hard limit.
- Public documentation uses OKF v0.2 plus the repository extensions. YAML, fields, timestamp, index, links, source-footnote matching and personal-path/credential screening passed.
- OpenSpec strict validation and Current Scenario coverage passed; final documentation closeout reruns only these affected checks and the public-document validation.

## Earlier scheduling comparison

This earlier comparison selected `source-size`, `styles`, `copy`, and `catalog`; it used report=false for both Runs. Both passed, with 52 identical atomic identities, statuses, attempts and frozen coverage associations. `comparable=true`, differences=[]; material digest `7363f6147b5dad37a630309a0dff964b5c2f040d4ec604c37230673f9c30a9c9`.

| Observation (ms) | workers=1 | workers=4 |
| --- | ---: | ---: |
| Run | 2026-09-27T10-39-56-693Z-94008285 | 2026-09-27T10-41-21-603Z-d1ae9175 |
| Wall | 84,695 | 80,649 |
| Build | 147 | 0 |
| Preparation | 38,010 | 36,442 |
| Resource wait | 972 | 0 |
| Execution | 45,336 | 44,642 |
| Cleanup | 140 | 144 |
| Report | 0 | 0 |

Phase values are aggregated observations and need not sum to wall time. The 4,046 ms difference is one observation of these four Definitions, not a general or stable speedup claim. Raw comparison is retained in `.test-results/integration/parallel-comparison.json`. The earlier 48-case comparison predates dependency-byte identity and is not the final comparison.

## Boundary snapshot before the approved full Run

- Complete fast and the final same-material comparison have passed as recorded below.
- Full Run `2026-09-27T10-43-30-718Z-5dcd279a` finished all 49 Definitions with a failed outcome. It retained browser fixture/startup failures, a zero-match Rust selector, stale packaged App failure, and a real Codex failure. Native opt-ins remained unset; native-upgrade execution remains unverified.
- The user explicitly authorized connector installation through the formal IPC in random isolated test profiles, registration of test-created process identities in the dedicated Run resource directory, and the fixed-prompt/token Codex call. Native producer integration and actual cancellation/upgrade verification are in progress. Authorization is not execution evidence; the existing Host and Preview lifecycle owners remain responsible for starting and stopping resources.
- No Current promotion, release, merge, self-hosted SDable workflow, Human Definition confirmation or Human Accept is inferred from this work.


## Integration closeout findings and evidence

- Retained failed Run `2026-09-27T08-30-09-617Z-b11deb02` exposed incomplete Tauri resource freezing and repeated per-leaf coverage that inflated the summary to 67,945,529 bytes. Resource selection now follows the frozen Tauri manifest, including individual files. Atomic facts reference frozen Definition identities; the shared coverage projection and Allure attachment reuse avoid duplicating bindings. The 32 MiB reader bound was not raised.
- Retained failed Run `2026-09-27T08-43-02-105Z-bb2eb144` exposed the debug-only Tauri plugin's unbound configuration type. The existing `Builder<R, ()>` ownership fixes inference without changing the plugin lifecycle. A real desktop debug test binary build passed; the earlier release build could not prove this debug path.
- Run `2026-09-27T08-53-28-729Z-8177a211` was cancelled after turn interruption. It settled 28/28 selected Definitions as appropriate and retained outcome=cancelled; its interruption-distorted duration is excluded from performance observations.
- Retained failed Run `2026-09-27T10-08-51-268Z-c284095d` reached the historical Authority conversion fixture. The fixture incorrectly derived v3 from Current schema v6 using an obsolete v4 text replacement. `quality/fixtures/authority-v3.sql` is the exact SQL from `f314b2f3b^`; the original two conversion, source-preservation, rejection and retry tests pass. The production converter and its version rejection remain unchanged.
- That Run's real nextest XML also exposed unrelated ignored tests in filtered reports. The shared Cargo selection parser now distinguishes selected ignored facts from exclusions. Actual Core full XML retains 604 passed / 2 ignored; desktop `control_plane::change` retains only 18 passed, excluding 498 explicit string-filter exclusions and 38 ignored tests outside that filter. Unknown or multiple filters are not guessed.
- Retained failed Run `2026-09-27T10-20-03-066Z-b8a8cb21` was 27 passed / 1 failed. Its nested material fixture inherited the outer Runner's explicit nextest path instead of using the fixture tool. The fixture now isolates and restores that binding; production precedence is unchanged. Explicit inherited-binding reproduction passed after the fix.
- Complete fast Run `2026-09-27T10-30-43-064Z-7cdaa40b` passed 28/28 Definitions: 1,225 passed atomic facts and 2 framework-declared skipped facts. Material digest `62590cc58350a705b4ac49f47193e2e09700bbb02d950abb18335e83ad8c8081`; summary 1,359,211 bytes; limitations=[]; Allure generated successfully with matching counts. Build/prepare/queue/execute/cleanup/report observations were 138,406 / 64,887 / 333,768 / 252,673 / 7,095 / 13,617 ms.
- This fast snapshot precedes the last failed-command receipt fix. Subsequent review found that Rust filtered reuse must retain any non-passing full-suite result and equal process expectations. A failed process expectation with completed passing leaves now adds an explicit failed command-step fact; it does not relabel those leaves. A temporary pre-fix reproduction produced Run=failed / Definition=failed / Allure=passed. Allure now rejects such contradictory old evidence as broken, and preserves a genuine failed step beside passed leaves. Final Runner focused tests: 42/42; reporting tests: 15/15, including real offline HTML generation. The final full Run uses these fixes.
- The completed fast summary and all 2,176 events passed their schemas and contiguous sequence/Run-identity checks. Both comparison summaries and their 82 / 79 events passed the same checks. Schema validation is supplemented by reporter identity, count, log and terminal-consistency tests.
- The workbench active-state projection passed 5/5 focused tests: only an owned Run handle plus persisted start without finish is shown as running; missing event-tail evidence is waiting, and missing ownership is unverified. Terminal facts are unchanged.
- Formatting was limited to task-owned Rust files. The repository read-projection test family was split by responsibility after formatting crossed the file bound; parent and child are 735 and 271 physical lines. All 23 affected tests passed. Writer inventory remains 86 reviewed boundaries.
- The full Run rejected the pre-existing packaged App binary's `plugin:wdio|execute` marker. That App binary and the source-built release binary had distinct hashes and build times. A subsequent fresh official `node scripts/package-tauri.mjs app` completed successfully after the migration identity repair below. Its source and packaged binaries are identical: 42,339,872 bytes, SHA-256 `468b018fd8a0fe8eb3f5b6492df91c4a0caec6b4ac089224b9444b9ebdfc1a33`. Web/native test-entry boundaries and all 16 storage-format compatibility checks passed. This did not install, replace or launch the user's running App.


## Full-run findings and material repair

- The completed full Run above retained 1,752 passed / 15 failed / 70 skipped / 3 timed-out / 1 incomplete atomic facts. It started at 10:43:30.718Z and ended at 10:52:31.003Z; raw failures remain in that Run. The desktop full Rust execution reported 516 passed / 38 skipped; neither skipped tests nor missing native prerequisites were counted as passed.
- The frozen Catalog had 38 Cargo string selectors. Read-only comparison to the actual Core (606) and desktop (554) JUnit names found only `native_preview::tests` with zero matches and no wrong-package-only matches. The baseline already used this obsolete selector. Catalog now selects `native_preview::`, which matches eight actual module tests. Exact ignored native selectors remain ignored unless their separate prerequisites and opt-in run are satisfied.
- Node/nextest raw receipts and Playwright output now use the existing executionId, preserving separate repeated/split executions without changing shared-execution semantics. Focused Runner tests passed 44/44, including real Node, nextest and browserless Playwright receipt isolation; writer inventory remained 86.
- Codex completed a real ACP turn but reported that `sdable_live_echo` was unavailable. The test built dynamic_tools without publishing the Session registry; the production command already publishes through `publish_turn_tools`, while the bridge lists only the registry. This defect exists in the fixed baseline too. The fixture now uses the production publication entry, clears before propagating errors and asserts one observed callback with the exact token; its structured-tool assertions remain. The later explicit Provider FinalAnswer correction is recorded below. The same construction omission was repaired in related direct-Host live fixtures without changing permissions, models, prompts or production Host behavior. Their compilation and the selected Catalog Codex live execution still require final verification; the other ignored live paths are not thereby proven.
- A fresh official App build succeeded, then the storage compatibility gate rejected changed published JSON migration hashes. Moving the cfg(test) path changed `include_str!("json_migration.rs")` bytes even though conversion behavior and fixtures were untouched. The original source bytes were restored, with one strictly checked test-only assembly file at its existing path and the test body solely under quality. Five published JSON migration checksums independently match the unchanged release lock again. Boundary success/tamper/missing-target tests passed 3/3. This avoids changing published identities or hashing a historical test-body copy in the production binary. Draft Session 16→17 and layout-v2 source bindings continue to reflect their current source materials; no old Run is reused as proof of these changed draft bytes.


## Earlier integration follow-up

- Complete fast Run `2026-09-27T11-19-37-180Z-5363ba97` passed 28/28 Definitions: 1,231 passed atomic facts and 2 framework-declared skipped facts; limitations=[]. Material digest `51d2671ccb34a481a2584eb3e044c534e396e4e0194ae3ff97d230ba91789a8f`; summary size 1,363,291 bytes. Build/prepare/queue/execute/cleanup/report observations were 208,591 / 55,175 / 389,206 / 242,359 / 9,754 / 15,141 ms. This snapshot precedes the final native resource producer and full-only browser resource edits.
- The independent complete Preview collection ran with two workers and no retries: 459 cases, 444 passed / 15 failed, about 5.4 minutes. Three failed description-fixture cases were then corrected to use the current projectId/translation input and passed focused verification. Twelve other browser failures remain under investigation. Unchanged test file bytes alone do not prove they failed before this task; no full browser run of the original baseline was obtained.
- Based on that actual collection duration, the full Preview Definition now requests two CPUs and 2,048 MiB, with a 900,000 ms whole-command budget. The per-case 60-second timeout, expectation timeout and zero-retry policy remain unchanged. The separate change-history browser Definition requests 1,024 MiB. These resource declarations require a fresh full Run and do not relabel the earlier timeout.
- Approved Codex Run `2026-09-27T11-30-09-296Z-5dce6e30` rejected a concurrent source change during material freezing, with 0/1 completed and outcome=failed/incomplete. No Provider call was started. A new Run will freeze the settled source; the rejected Run is retained as evidence of the material guard.
- The exact published JSON migration owner is SHA-256 `72a859b1055d86fc4c3df0a1214eb084ff1444fbcee318788d6cb3a5d347ddca`. Its restored module assembly compiled and all five affected Rust tests passed; the boundary success/tamper/missing-target suite passed 3/3. The source-size rule still prohibits include! as a file-splitting escape.

- The current fast summary and all 2,176 events passed their JSON schemas, contiguous sequence and Run identity checks.
- The next approved Codex Run `2026-09-27T11-33-03-586Z-9fbcae7e` completed a real turn: the exact echo callback ran once with the expected token. The Run correctly remained failed because the legacy assertion compared all assistant text, including commentary, with the final-answer token. Current `agent-conversation` already specifies optional Provider-owned message phases. The fixture now requires exactly one explicit FinalAnswer text equal to the token and a normally completed Turn, while retaining the exact callback argument/count and structured-tool assertions. It does not infer a final answer from the last line, relax the output to substring matching, or change production normalization. Fresh execution is still required after this assertion repair.
- Read-only inspection of the twelve remaining Preview failures found no common migration/import failure: the trace pages loaded their bundles. Three change-detail status cases conflict with current running-state presentation, with one fixture overlay also intercepting the status action; session queue cases lack the expected Send control. The other failures concern activity details, exit state, deletion step count, custom-Agent persistence and settings overflow. The exact causes and original-baseline execution status remain unconfirmed; no assertion was weakened to remove these failures.

- After the final shared Host lifecycle refactor, official App packaging completed again: source and packaged binaries both 42,380,144 bytes, SHA-256 `01b1a2abaecd77c2dcb8160d468064ddeb3a210e5910e7bb54f3b14a1d0cde83`. Production web/native boundaries and all 16 storage-format checks passed. The log is `.test-results/integration/package-app-closeout.log`; no installation or user-App replacement occurred.
- Native registration is now produced through the existing Runtime and process executor. The stdin launch gate persists Node process identity before releasing execution; registration failure kills/reaps, and parent EOF does not launch Node. Focused success/rejection, parent-EOF and Cua success/failure/registration-rejection tests passed, plus an actual detached Node receipt handshake. The history driver now uses the frozen current Provider, matching Runner cleanup; the staged old Provider wrote a different process-state format and could not safely be paired with current stop. These focused tests do not replace real App cancellation or native upgrade proof.

- Final native consumer review separated confirmed cleanup from complete execution identity. Early startup failure/cancellation can truthfully finish cleaning a partial receipt; a native result cannot pass without Cua, Node and Preview identities. A real framework-style passing JUnit leaf with either Cua-only or Node+Preview-without-Cua receipt remains a passed leaf beneath an incomplete step. Native cleanup tests were extracted by process/resource lifecycle responsibility; both Runner test files passed 47/47. The current full snapshot precedes this stricter malformed-receipt guard; subsequent fast and focused native runs will exercise it.
- Full Run `2026-09-27T11-47-23-436Z-9ac65fcb` froze the new official App and authorized native/Provider bindings. Its early release-framework failure identified an unregistered new native receipt writer. The writer is now explicitly inventoried as a development-only, private-execution resource owner with its two exact publication site digests; all 87 writer boundaries passed the ownership gate. The earlier failure remains in the frozen Run.

- The same frozen full Run exposed the production-style fixture's `harness-*.css` filename assumption: a frozen source directory is named `source`, so Vite emitted `source-CDEQpknl.css` with the same content hash. Both style consumers now read the stylesheet links in the isolated build's `index.html` order, through the existing built-App fixture. The original failing case and related Composer cases passed 14/14; root `dist/assets` and the filename-prefix assumption have no remaining consumers in the Preview collection.
- That Run's native history case started an isolated App and confirmed cleanup of Cua, Node and Preview identities, then failed before any Provider call because the dev-mode Host could not resolve packaged resources (90503). The failure remains in its Run; the fixture is being corrected at the packaged-App preparation boundary without relaxing the empty-startup-diagnostics assertion.

## Approved native and Provider closeout

- Full Run `2026-09-27T11-47-23-436Z-9ac65fcb` finished 49/49 at 12:03:55.011Z with outcome=failed. It retains 2,329 passed / 16 failed / 40 skipped / 3 timed-out atomic facts (including explicit command-step facts). Material digest is `44487293d5f372c011ef5dd98e4dd92586d53114fe7821723010aae44520c861`. The summary and all 4,056 contiguous events passed their schemas and Run identity checks.
- In that frozen Run, `codex-live` passed its build and real Provider case. The normally completed Turn invoked the governed echo callback exactly once with the exact token and emitted exactly one explicit FinalAnswer matching the expected text. This proves the selected Codex connector/Provider path; Claude, Cursor and OpenCode remained environment-unavailable, and the missing container implementation remained unimplemented.
- Both native definitions failed at the startup-resource gate, with confirmed cleanup of their registered Cua/Node and Preview lifecycle. Storage nevertheless retained independently inspectable IPC facts: original application bytes and legacy Project backup preserved, layout 1 to 2 upgrade, restart readback equal, and first/repeated opening ready without replacing the progress dialog. Those partial facts do not promote the failed native Definition to passed.
- The shared resource failure was traced to the test path, not missing packaged files. Tauri's locked `StartingBinary` rejects executable paths with symlink ancestors; macOS `tmpdir()` returned `/var/folders/...`, whose `/var` ancestor is a link. A separate Rust probe preserved that spelling in `current_exe()` and returned `/private/var/...` when launched by its real path. Both native drivers now canonicalize their temporary root before deriving any build/App path. History also uses the same isolated packaged-App preparation as storage. Product resource resolution and startup diagnostics are unchanged; actual post-fix native verification is recorded separately.
- The new packaged-App helper has six reviewed write sites, all in test-owned temporary source/runtime/configuration/evidence. Writer ownership now passes all 88 boundaries.
- Cargo build parallelism now inherits each execution's allocated CPU through `CARGO_BUILD_JOBS`, including nested native builds. The scheduler passes its actual CPU budget, not the unbounded requested worker count. A shared Catalog/execution rule rejects overriding `-j`, `--jobs`, `--config` and step-level `CARGO_BUILD_JOBS`; test harness arguments after `--` retain their distinct meaning. Runner regressions passed 49/49 and Catalog validation/publication regressions 5/5. This is executor concurrency control, not an OS CPU hard quota.
- After these changes, strict OpenSpec validation passed 48/48, Current Scenario coverage passed 11/11, and `git diff --check` passed.

## Browser baseline attribution

- Exact tracked baseline `2756d022edcbafa6be915c4cc009dd52dd681b61` was exported into `.test-results/integration/baseline-2756d022`; the original checkout was untouched. A direct Vite production build passed. Its eight original Preview files ran with two workers, zero retries and the current installed dependency CoW copy: 56 cases, 44 passed and 12 failed (including one timed-out case), 87.8 seconds.
- All twelve target names, result states and first assertion errors/locators/expected/received values match the current full Run. Seven test files are byte-identical; the eighth differs only in the locales import's directory depth. This establishes that those failures occur in the original source and are not introduced by the test-path migration. The baseline and current locks differ, with `fast-xml-parser@5.11.1` the sole direct dependency addition; this is original-source/current-installed-dependency evidence, not an independently reinstalled historical environment or a product root-cause diagnosis. Raw JSON and traces are retained under the exported baseline's `.test-results/playwright/`.
- The full Run also retained a separate 60,013 ms timeout in `preview-record writes a usable fixture set from real responses`. Its trace establishes only a wait for the recording subprocess; it does not identify which internal stage stalled. A focused single-worker execution passed 1/1 in 2.8 seconds and three deliberate repetitions passed 3/3 in 5.4 seconds with unchanged recording/body/digest assertions. The cause remains unconfirmed; no timeout was raised and the original failure was not overwritten.

## Final budget and native observer checks

- A real Node 24 probe confirmed that the last `--test-concurrency` argument wins. Catalog publication and execution now use the same rejection rule, including parameter expansion; a step cannot replace its assigned workers with a later flag. The focused Catalog and Runner selection passed 48/48 after this repair. Storage writer ownership passed 88 boundaries, source-size passed, and the quality boundary passed 2,757 files / 188 private Rust assembly points.
- Cancellation observation attempts `2026-09-27T12-07-33-197Z-081c7b89` and `2026-09-27T12-21-26-062Z-01c77409` settled as cancelled but do not prove an observed App was cancelled: the first observer used the wrong process-identity helper, and the second raced the fixture's deliberate bootstrap stop. The observer now uses the registered helper, skips the short bootstrap, rechecks the observed generation after endpoint readiness, and tolerates disappearance only when that generation has actually ended. Live ownership errors still fail.
- Attempt `2026-09-27T12-36-34-165Z-87cba216` omitted the explicit native opt-in in its invocation and correctly recorded environment-unavailable without launching an App. Its evidence remains separate. The subsequent invocation supplies the approved bindings explicitly. The prior canonical-path startup diagnostics are an empty array; this confirms removal of the earlier resource-resolution failure, but is not by itself upgrade or cancellation acceptance.

- Run `2026-09-27T12-38-09-195Z-9e0b0878` failed before App launch. A manually copied native Cargo target retained a Tauri permission manifest whose internal paths pointed into an older temporary target. After that completed target's unused build cache was removed, the copied cache could not resolve those paths. The source, failure record and packaged App were preserved; cleanup was checked against process/open-file state and preservation hashes.
- Follow-up source inspection found the same nested absolute-path shape in the root target used by Runner cloning. An isolated two-crate Cargo probe reproduced it without external dependencies: Cargo relocated the outer `DEP_*` path, kept the provider fresh, and left the payload's inner path pointing at the first target. The consumer rejected the moved path with exit 101. This establishes a freeze-boundary defect, rather than only a missing-file symptom. The active delta now requires derived caches to avoid mutable outputs from the original workspace or other Runs; Runner now generates a private Cargo target from empty, using Cargo's normal build lifecycle. Raw probe evidence remains under `.test-results/integration/cargo-cache-relocation-probe/`.

- The cache-boundary regression is now in `test-workbench`: two real local Cargo crates establish the old copied-cache failure (exit 101), then use `freezeMaterial` and `executeStep` to prove success from a fresh private target with internal paths pointing into that target. This new regression passed 1/1; two existing material-selection tests, syntax and source-size checks also passed. No shared-cache owner or path-rewriting fallback was added.
- Actual App cancellation passed in Run `2026-09-27T12-46-53-262Z-4561309a`, ended at 12:59:22.054Z. The observer first confirmed App PID 59570 at its recorded generation, its executable and WebDriver endpoint; cancellation then removed that App generation, all registered Cua/Node and Preview process groups, and the Preview process receipt. Cleanup has complete=true, identityComplete=true and errors=[]. Raw proof is `.test-results/integration/native-cancel-actual.json`. The Run truthfully remains cancelled and retains a failed interrupted Rust leaf plus a cancelled command-step fact. It used a fresh native App target; the outer Run snapshot predates removal of Runner target cloning, so subsequent integration verifies that separate material repair.


## Isolated native upgrade and restart readback

- Run `2026-09-27T13-02-21-180Z-5b8ba91d` used a fresh private Runner Cargo target and completed its initial desktop test build in 346 seconds. This directly exercises the repaired cache boundary. The Run remains failed: `change-history-native` failed while `storage-upgrade-native` passed. Its summary and all 378 contiguous events passed schema, Run identity and terminal-outcome checks. Material digest: `aebc895f9f29dae90607744bb2649c86e9441bf563dd2f466c128bdd4bb3e338`.
- The passed native upgrade scope completed in 505,296 ms. It verified byte-preserved legacy application sources and Project backup, Project layout 1 to 2 preparation, original Change/history/command receipt readback across two restarts, and ordinary second opening without repeating migration. The Project entry reached Board automatically through one persistent progress dialog; all four startup diagnostic records were empty. Evidence is the Run-linked `storage-evidence.json`; this scope deliberately makes no Provider call. Core fault-injection tests establish interruption/recovery separately; this native run does not claim an injected upgrade interruption.
- The history failure followed a completed real Codex Turn, exactly one Draft and one `changeCreated` event, then an App restart. Read-only inspection of that unique test profile retained one Change, one history event and one Turn. Source tracing identified the first missing prerequisite: the fixture waited for application preparation and listed the registry, then called `query_changes` before `prepare_project`. Application startup intentionally does not activate ordinary registered Projects; Project preparation owns both Change admission and Session hydration. The old `[object Object]` error prevents the original log from independently identifying the precise command; this conclusion is established by the source call order and admission gate, not by an invented dynamic error code.
- The fixture now follows the existing Current `project-management` requirement for opening registered Projects: call formal `prepare_project`, wait for `get_project_preparation` to become ready, then run the unchanged Change, Turn and history readback assertions. It does not register twice or change Host activation. The shared native WebDriver adapter preserves command, code and redacted diagnostics, and distinguishes an IPC rejection from a domain preparation snapshot containing an error. Success, rejected IPC, failed response, ready/blocked preparation and timeout regressions passed 4/4. Both original drivers use that one implementation; no lifecycle owner was added.
- The old temporary-root reuse setting is rejected before source or evidence writes. Its focused regression preserved the prior evidence bytes and created no phase record. Completed isolated test caches were reclaimed only after process/open-file checks, retaining source, packaged App, AppData and evidence with preservation hashes. No ordinary user profile or installed App was removed or replaced.

## 2026-09-28 Application preparation receipt regression

- Root cause: b6d0b86f3 added only a cfg(test) path attribute to configuration_storage.rs, but application_storage::step_checksum hashes that file's full bytes together with application_storage/sources.rs. The original fingerprint is sha256:6db77b71d0e3da41ee5fda00d5f3eabd7c818ad8146b6a4f2b40bbee3e8a0f78; the test-relocation build produced sha256:ea1d02dfbb242f046f21c63f97c81a3ecc76a6f28e2d3ea73bcce8f222a27e3f. Read-only inspection found an original completed receipt, matching database generation and refusal barrier, application layout 1, and SQLite integrity ok.
- Restore the exact original configuration_storage source bytes (SHA-256 4a8b77de6e878d7ca444a968d40012c2d70d27bf975f897d41f97324e8130877). Reuse the registered test-only assembly pattern; test bodies remain under quality/. Extend its existing boundary checker to recognize the exact default module path as well as explicit paths. Owner digest, guarded entry, assembly contents and target presence remain mandatory. Preparation and restore validation are unchanged.
- The same configuration source also participates in the proposed Project layout-v2 executor fingerprint. Its existing exact pending-plan validation is unchanged; no Project receipt was modified. Frozen published layout-v1 source bytes and the release compatibility lock are unchanged.
- The established model keeps migration checksums/history immutable; see [Flyway schema history and validation](https://documentation.red-gate.com/flyway/flyway-concepts/migrations/flyway-schema-history-table). No migration framework, new production state, receipt rewrite or automatic rollback was introduced.
- Before repair, all three new published-receipt tests failed: fingerprint mismatch, completed/recovery startup with Invalid application preparation receipt, and explicit backup restore with Application backup request changed.
- After repair: cargo test -p sdable-desktop --lib --no-default-features application_storage::tests -- --nocapture passed 17/17. It covers exact historical fingerprint, clean/seven-source preparation, completed restart, sealed-stage resume without reconversion, restored-state restart, unknown fingerprints, malformed request identity, changed backup, later business writes, WAL backup and missing/foreign schema rejection.
- cargo test -p sdable-core --lib storage passed 119/119, including all five configuration_storage tests through the default-path assembly and Project upgrade/restore/abort/restart regressions.
- Node quality-boundary, test-catalog and storage-compatibility contract selection passed 20/20. Current Scenario coverage passed. Boundary checks exercise both registered assemblies and reject changed source bytes, injected assembly bodies, missing guards and missing targets.
- Source-size, 88 registered storage-writer boundaries, release-framework, git diff --check and strict OpenSpec validation of build-test-workbench passed. cargo build -p sdable-desktop --bin sdable-desktop --no-default-features passed with existing unused-code warnings. Its compiled compatibility manifest passed all 19 formats.
- The rebuilt CLI exercised sanitized repository fixtures for clean installation and seven legacy stores. Each prepared successfully, reopened a second time without changing receipt/database/barrier bytes, rejected an unknown checksum without rewriting state, restored the original collection explicitly, then blocked automatic re-upgrade. Local result: .test-results/application-preparation-receipt/fixture-validation.json.
- A read-only inspect through the rebuilt executable reported all seven actual application stores and removal data current. The original receipt checksum now exactly matches the rebuilt source. This did not execute prepare/restore against the actual profile and does not prove a desktop-window restart or real Agent acceptance.
- Automatic approval review rejected an attempted copy of actual application state into the test-results directory because sensitive-data duplication lacked explicit authorization. No copy occurred; use the sanitized fixture proof and read-only inspection above. Formal App installation/restart and real Provider verification remain unperformed.
- A second, unapplied patch would admit only the precise test-relocation fingerprint while the current executor still matches the exact original fingerprint. Automatic approval review rejected this integrity-gate change for lack of explicit authorization. The review artifact is .test-results/application-preparation-receipt/historical-checksum-review.patch; user approval remains pending. The corresponding storage-compatibility Scenario is Proposed and unimplemented. Receipts written by that test-relocation build remain rejected by the unchanged gate; this limitation is not claimed fixed.

## 2026-09-28：未实施指纹对白名单提案撤回

上文记录保留为当时证据。后续设计明确不引入指纹对白名单；该未实施 Scenario 已移除，正常打开与逐步升级的新语义归属 unify-stepwise-storage-upgrades。此处不宣称新实现已验收。


## 2026-09-28 单元测试就近与边界简化

本轮使用独立 worktree 的 `codex/test-boundary-simplification` 分支，由两个 gpt-6-sol 子代理分别处理 Rust 布局和边界/打包检查，gpt-6-luna 处理文档并独立复审，主代理协调统一编译与验证。最终打包前将基线前移到 init 的 `64188ee29`，保留并发的 Composer IME 修复。

- 206 个测试文件就近搬迁，196 个直接测试入口及其子模块保持原 namespace。另 62 个 quality Rust 文件只添加原生文件级 `#![cfg(test)]`；集成/native/live 套件继续留在 quality，10 个摘要锁定 owner 的 13 个入口保留原路径。
- 搬迁正文逐字节比对仅允许：文件级测试 guard、模块路径调整，以及 include_str/include_bytes 到同一目标的相对路径变化。生产 Rust diff 仅有测试模块 `#[path]` 属性变化，无业务行为修改。
- 34 份参与存储迁移摘要的来源文件字节保持相同；兼容性 lock、历史摘要算法和正式数据均未修改。删除 194 项普通测试装配登记，未添加新的逐文件名单。
- `cargo test --workspace --lib --no-default-features --locked -- --list` 实际收集 1,242 个用例。静态证据中 25 个父模块别名按 Git HEAD 原声明校正后，876 个搬迁用例全部出现在真实列表中，无丢失或重复。
- 首轮原生 Cargo 默认同进程并发执行：Core 609 passed、2 ignored；Host 574 passed、2 failed、42 ignored。失败是 process suite 比较共享全局 active_process_count 时被其他测试改变，相关测试断言与产品实现未改动。保留原失败日志，不把目录搬迁宣称为修复此测试执行前提。
- 使用仓库锁定 nextest 0.9.146（4 workers、0 retries、no-fail-fast）逐用例隔离进程：**1,198 passed、44 skipped、0 failed**。包含上述两个 process 用例、全部 Core/Host 库测试及 Preview Tauri integration crate 的 13 个测试。外部 Provider/native live 忽略项未伪装为执行通过。
- 初轮相关 Node 合约/脚本测试 58/58 passed；补齐发布影响排除后，最终边界、发布分类与打包顺序测试 24/24 passed。覆盖新增普通单测无需登记、原生文件隔离、生产依赖测试拒绝、缺失目标、单测-only 与混合发布影响、构建前失败零 Tauri 调用，以及构建后不合格产物仍失败。
- OpenSpec strict、Current Scenario coverage 关联、source-size、storage writers（88 个生产边界）、发布框架和 git diff --check 通过。公开文档检查了 YAML 必填项、真实时间、sources/footnotes、索引与敏感路径。
- 原始证据保存在本 worktree 的 `.test-results/unit-test-layout/`，包括 before/after/body-evidence、cargo-list、cargo-tests、nextest、node-tests 与 final-boundary-tests 日志；它们分别记录编译发现和实际执行，未创建虚假的 Runner Run 或 Human Accept。

实际 `pnpm package:app` 返回 0：source boundary 0.250s、Tauri build 137.032s、artifact boundary 0.071s、bundle check 1.872s。成功生成独立 worktree 的 `target/release/bundle/macos/SDable.app`，正式资源与原生测试 marker 检查通过，编译后的 16 种 App 存储格式与原兼容性约束相符。未安装或启动日常 App，也未改动日常用户数据。此轮不推广 Current，不代表完整 full 发布资格或真实桌面/Provider 已重新验收。

## 2026-10-05 按文件命名识别测试

原始 `pnpm package:app` 在源码边界阶段拒绝 `connectors/codex-acp/ContextObservation.test.ts`。原因是共享识别器和源码依赖检查各自维护目录许可表，将目录登记当成测试身份；同一遗漏还使新目录中的 Rust 隔离、生产依赖和部分后缀的发布分类失效。旧实现下新增回归实际失败，覆盖这些关联路径。

删除目录许可表、`isAdjacent*UnitTest` 入口及已无用途的 `productNameExceptions` 配置。JS/TS 使用 `.test` / `.spec` 后缀或 `test` / `spec` 文件名和语言扩展名，Rust 保留已有测试文件命名与 `#![cfg(test)]` 约定。质量与发布检查共用命名匹配。生产依赖检查覆盖未登记目录，并区分本地文件引用和包名；开发自动化的编译/权限边界及正式产物检查保持有效。参考 [Jest testMatch 默认规则](https://jestjs.io/docs/configuration#testmatch-arraystring)，本次不引入 Jest，也不将文件名视为测试执行证据。

| 实际验证 | 结果与范围 |
| --- | --- |
| `node --test quality/cases/contracts/quality-boundary.test.ts quality/cases/scripts/release-framework.test.ts quality/cases/scripts/package-tauri.test.ts connectors/codex-acp/ContextObservation.test.ts` | 27 passed、0 failed、0 skipped；包含新目录/根目录识别、生产测试依赖拒绝与修正后恢复、外部包名、Rust 文件 guard 与真实 rustc 隔离、发布混合变更及打包失败传播。 |
| `node quality/checks/check-quality-boundary.ts` | 通过，原 Connector 误拒消失。 |
| `tsc -p tsconfig.node.json` 与 `tsc -p tsconfig.tests.json`，均带 `--noEmit --incremental false --pretty false` | 两组通过。 |
| staged OpenSpec CLI：`validate build-test-workbench --strict --json`、`validate release-verification --type spec --strict --json` | active Change 和受影响 Current 各 1/1 通过。 |
| `validateCatalog` 与 `buildCoverageMatrix` | Catalog 结构有效；Current 共 1,548 个 Scenario，`release-verification` 18 个均有绑定。修改前后全局均有 33 个无绑定 Scenario、36 项待维护，不记为全局 coverage 通过。 |
| `node quality/checks/check-source-size.ts`、`git diff --check`、旧目录许可/函数/例外字段残留搜索 | 通过；相关旧入口零残留。 |
| 本次变更文件的 `classifyReleaseImpact` | 无产品发布影响、无未知路径。 |

原始 `pnpm package:app` 复验退出码为 0：源码门禁 0.379s、Tauri build 107.978s、前端产物边界 0.102s、Bundle 检查 2.512s。构建内 Connector 单测 4/4、完整 TypeScript（4 个项目、706 个维护源码）、前端及原生 release 构建均通过；生成 `target/release/bundle/macos/SDable.app`，正式 Bundle 资源、原生测试 marker 和 18 种存储格式检查通过。

已有全局发布归属检查在修改前返回 1，未分类路径为 `connectors/codex-acp/ContextObservation.ts`、`connectors/codex-acp/LICENSE`、`connectors/codex-acp/PROVENANCE.md`、`connectors/codex-acp/source.patch`、`scripts/build-codex-acp.ts` 和 `scripts/stage-web-preview-runtime.ts`。本次不修改这些路径的发布归属。构建另报告 npm 用户配置警告、24 条 Rust unused/dead-code 警告及 notices `missingTexts: 1`；未阻塞普通本地打包，保留现象，不扩展调查或修复。

验证由外部 Agent 通过本地 CLI 执行；未安装或启动 App、未执行真实 Provider Turn，不推广 Current，也不代表完整 full 发布资格或 Human Accept。

## 2026-10-13 Host 编译夹具被打包源码门禁拒绝

基于 `init` 的 `681f02b59` 复现：`node quality/checks/check-quality-boundary.ts` 返回 1，报告 `apps/desktop/host/src/lib.rs: product dependency on quality/ is not an allowed assembly point`。

问题归集与修复边界：实际被拒绝的是 `lib.rs:833` 引用的 `quality/fixtures/managed-execution-boundaries.rs`，其专用 cfg 入口用于把正反例作为真实 Host 的普通同级调用方编译。源码门禁只识别既有单测和开发自动化装配，未识别这一编译夹具。窗口生命周期单测入口合规。修复由质量边界检查器拥有：精确登记 Host 编译入口，并要求目标存在且首行为 `#![cfg(sdable_managed_boundary_fixture)]`；夹具补齐该文件级保护。保持普通调用方的可见性验证，不把夹具改成 `cfg(test)` 单测、不扩大生产 API，不修改 Host 业务代码。

| 实际验证 | 结果与范围 |
| --- | --- |
| `node --test quality/cases/contracts/quality-boundary.test.ts quality/cases/scripts/package-tauri.test.ts` | 17 passed、0 failed、0 skipped；覆盖合法装配、缺失目标、错误 cfg、错误路径、未授权调用方、真实 rustc 启用/排除对照和打包失败顺序。 |
| `node quality/checks/check-quality-boundary.ts` | 通过，原打包源码拒绝消失。 |
| staged OpenSpec CLI：`validate build-test-workbench --strict --no-interactive` 与 `validate release-verification --type spec --strict --no-interactive` | active Change 与 Current 校验通过；本次仅复用原 Scenario，未修改产品 Requirement 或推广 Current。 |
| `node quality/run-test-plan.ts coverage`、`validateCatalog` 与 `projectScenarios` | 命令返回 0、Catalog 结构有效；Current 1,676 个 Scenario 中 1,629 个有绑定，50 项待维护。受影响 `release-verification` 的 22 项全部有绑定、无待维护；全局结果不记为 coverage 全通过，Spec 与 Catalog 均未修改。 |
| `node quality/typecheck.ts` | 失败：未改动的 `apps/desktop/src/lib/desktop.test.ts:121–122` 向 UUID 参数传入 `"request"`，产生两项 TS2345。仅该项目失败，无未覆盖或未迁移源码；本次修改的检查器与回归文件没有类型诊断。 |
| `node quality/checks/check-source-size.ts` | 失败：未改动的 `apps/desktop/host/src/lib.rs:650` 使用 `include!`，被现有语义模块规则拒绝。未放宽规则或追加修复；本次修改的行为文件均远低于 900 行。 |
| `pnpm package:app` | 返回 0；source boundary 0.548s、Tauri build 172.922s、artifact boundary 0.087s、bundle check 2.270s。生成 `target/release/bundle/macos/SDable.app`，正式 Bundle 资源、原生测试 marker 与 19 种存储格式校验通过。日志保留于 `.test-results/package-boundary-fix-20261013/package-app.log`。 |

上述 TypeScript、源码结构和全局 coverage 问题不阻塞本次实际打包；相关产品源码、测试和 Catalog 与 HEAD 相同，只记录现象及影响，不扩展调查或修复。构建另保留前端动态导入提示、Core 1 条与 Host 34 条 unused/dead-code 等警告。

本次为外部 CLI 工程验证，未安装或启动 App、未执行真实 Provider Turn 或完整 Host 编译边界套件，不代表完整 full 发布资格或 Human Accept。
