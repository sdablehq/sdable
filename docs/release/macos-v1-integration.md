# macOS v1 engineering integration

This batch combines committed implementation lines in an isolated worktree. It
is an engineering integration, not Core Ready, Human Accept, a published build,
or validation of the running user App. Current Specifications are not promoted.

## Exact source basis

- Common baseline: `b3d74c5f5272bb585ee3b8852f44a26bbf1f2cae`.
- C update/release and investigation documents: `546414bafc44ef78123063feed9c643229497093`.
- A execution experience: `5f969fb8f2fc6013490b70667e28c6a1b6f06124`.
- A integration boundary: `ad592035752f371aaeeb776db6b818191870006a`.
- B precise Definition confirmation/recovery/context: `1f9c996a4ce1ed75889d73d762c015cc8500d914`.

## Reconciliation

C's complete public README and third-party provenance replace the older parallel
license additions. ReactBits keeps its original license. B's later ACP preparation
experiment explicitly corrects earlier evidence claims and keeps its observation
instrumentation and recovery limitations. Equivalent cancellation implementations
are not duplicated.

Both receipt tests remain: C proves terminal Turn receipts need reconciliation;
B proves receipts never invent Definition confirmation. A's durable actual-task
Parts and Change summaries coexist with B's typed proposal identity and admitted
material basis. Both pass through C's existing exit admission fence. The Context
schema remains B's version 14. Reachability reads keep A's latest Accepted selection.

The integration fixes only test/index seams: C's ordinary-message registration
fixture supplies no confirmation identity or basis; About checks include its locale;
the continuation instruction check follows A's i18n owner; native command parity
scans all frontend sources and recognizes restricted Rust visibility. All 162
registrations and argument lists are checked. Direct update query/action rejection,
visible errors and release of pending state remain checked; no missing command is
excluded. Production behavior was not patched to satisfy these source checks.

## Combined verification, 2026-09-10

- All contracts: 334 passed.
- Core library: 359 passed, 1 explicitly ignored packaged-runtime test.
- Host library, serial: 248 passed, 21 explicit live/packaged tests ignored.
- Actual build script sequence: runtime build, TypeScript project build and Vite
  production build passed. `pnpm build` itself stopped at pnpm's copied dependency
  metadata purge guard; the exact three configured build steps were run directly.
- OpenSpec `validate --all --strict`: 65 passed, zero failures.
- Staged OpenSpec boundary, Current Scenario coverage preflight, source size,
  product copy and native command parity passed.
- Staged and unstaged whitespace checks passed.

Logs are local artifacts under `.runtime/integration-logs/`. Dependencies and Cargo
cache were independently APFS-cloned; OpenSpec, Tilt and notice resources were
copied into this worktree. No cache write targets another worktree. Sandbox socket
restrictions required rerunning contracts outside the sandbox. Host compilation
first required copied packaging resources, then the ordinary-message test signature
repair; the final full library run passed.

## Remaining boundaries

This batch made no GUI interaction or model call. The Definition UI projection follow-up is recorded below; Settings follow-up
commits require their own integration and affected checks.
The native workflow, actual Preview/Capture/Evidence and Reachability acceptance,
production signing/notarization, public HTTPS distribution, updater installation
and restart remain governed by the existing release checklist and evidence limits.
Provider-owned background tool cleanup is investigation only: neither its failure
propagation nor completed-Turn background process ownership is repaired by this
merge. See `agent-tool-stop-investigation.md` in the active updater Change.


## Definition recovery UI and public documentation follow-up

Integrated source `26dc2cf058aa9e8f6d1a247caf3709a51a4fa3a7` without conflicts.
Recovery feedback survives detail remounting, while refreshed durable Turn/Action
facts decide whether recovery remains available. No backend implementation changed.

- Six rendered-browser confirmation/recovery tests passed with mocked local Host
  responses; no model or user App interaction was made.
- Fifteen affected contracts, TypeScript project checks, source size, Current
  coverage and the Definition delta strict validation passed.
- Public trial and responsibility summaries replace two internal coordination
  documents. Their active verification/design references were updated; both
  referenced Changes pass strict validation. Bounded path/key-pattern checks of
  the replacement texts passed. This is not certification of the full export.
- No Core/Host suite or App build was repeated for this UI-only batch.

The isolated runtime training workflow remains unaccepted: no Ready claim, and
Reachability remains Draft. This UI merge does not accept the experiment or any
other Change on behalf of Human.


## Settings follow-up

Integrated `4c539121a4be331ca1b34850476ff9d042726563` without conflicts over the
Definition recovery UI. Settings retains ACP recovery actions after failures and
projects confirmed Bundle installation directories plus current catalog configuration.
No installation history is inferred from the configured catalog.

The integrated tree passed 24 related contracts, strict application TypeScript checks
(including unused symbols), both affected delta validations, source size, product copy
and style checks. The unchanged source branch's eight browser tests and sixteen
Bundle tests (one explicit release-catalog test ignored) are documented in
`openspec/changes/finish-macos-settings/verification.md`; those independent results
are not relabeled as new combined executions. No Core/Host full suite or App build
was repeated. The update-owner follow-up and one final isolated App build remain.


## Direct ACP connection ownership follow-up

Integrated `86f02054fa04f9902450f81824b17455f56189f0` without conflicts. The current
App instance retains direct ACP process owners across Session/cache retirement;
confirmed exit/update sends EOF and waits the actual direct Child with a shared
bounded deadline. Failed/unknown shutdown remains retryable, and connection
registration participates in the fence. Ordinary Turn Stop retains its own semantics.

Combined Host checks: Agent runtime 49 passed / 12 explicit live tests ignored;
control-plane 38 passed; Bundle 16 passed / 1 explicit release-catalog test ignored.
The first runtime run exposed a test observation race: request cancellation can
respond before the following Session cancellation notification is processed. The
fixture now checks that notification after its existing subsequent Turn response,
using protocol input order instead of a sleep. No production behavior was changed
for this test. Twenty-four related contracts, 66 strict OpenSpec items, source size,
product copy and 162-command native parity passed.

This implements bounded direct-connection closeout, not arbitrary Provider descendant
cleanup. It adds no cross-restart receipt; an App restart or missing in-memory owner
cannot establish that historical background tools are gone. The earlier investigation
is retained with its limits, not relabeled as complete cleanup.

The final local review artifact uses temporary packaging overrides:
`com.sdable.macos-v1-review`, product name `SDable v1 Preview`, debug App bundle.
The default product configuration remains unchanged. This new identifier does not
share the earlier runtime-reliability training data. The build is performed only
after the integration commit; its exact source hash, binary hash and packaged resource
manifest are local artifact provenance, not a public signing/notarization claim.
No GUI or paid model verification is performed by this integration task.
