# 2026-09-09 verification

Unproved: one-confirmation busy installation after receipt-settlement repair,
Provider-owned yielded exec termination, persistence failure injection, official
signing/notarization and public HTTPS delivery. These remain release gates.

Passed:

- OpenSpec strict validation for `add-macos-app-update`.
- Current scenario catalog preflight: 151 Scenarios, 38 Definitions, zero unbound Current Scenarios.
  Proposed App scenarios are explicitly mapped in coverage.md and retain pending proof limits.
- TypeScript application and build-tool configuration checks (isolated build-info files).
- `cargo check -p sdable-desktop --offline`.
- Four `control_plane::exit::tests`, including registration/fence serialization and
  exit cancellation not releasing an installation fence.
- `app_update_tests::signed_update_download_and_isolated_install`: real ephemeral
  key signing; local HTTP download; byte progress; replacement of temporary macOS
  bundle; tampered signature rejection; HTTP 503 and successful retry; malformed
  archive failure preserving the installed fixture. No actual installed App touched.

The first integration attempt was blocked by sandbox loopback binding; the authorized
local-network retry passed. No private key or signing output was retained.

Follow-up review fixed existing-Session Turn admission, not just Session creation.
Five ExitCoordinator tests pass, including real persisted Discussion/Change Session
registration under a deterministic concurrent fence. Provider transport cancellation
for a just-submitted Turn remains owned by the reliability integration verification.

Production-entry regression test: `agent_turn_registration_tests` invokes the actual
`register_active_agent_turn` with an idle durable Discussion/Change Session, asserts
the exact update-admission error and no durable mutation. Temporarily removing
`state.exit().admit` from that production function made this test fail at
“fence must reject production registration”; restoring it made the test pass.
The dependency interface supplies only existing coordinator/registry/session/runtime
owners; it has no second lifecycle state. Existing registered Discussion Turn can
still persist terminal state while the installation fence is held.

Still unproved here: full `TypedActionDispatch::begin`/failure settlement through the
concrete Wry Host when a fence intervenes between Action and Turn. It remains a
native/Host integration item; coordinator tests do not replace this proof.

Native rehearsal follow-up found the busy confirmation initially rejected by
Tauri ACL: `dialog.message not allowed`. Main-window capability now grants only
`dialog:allow-message`, the current dialog plugin command used by `ask`. No file
open/save or raw updater permission is added. Native confirmation/cancel/install
verification must be repeated on the rebuilt App; the permission edit alone is
not that proof.

## Isolated native rehearsal

- Both task-owned 0.0.1/0.0.2 Apps use `com.sdable.update-rehearsal`, an independent
  data root and temporary updater signing key. Final packaged notices were verified
  separately. No existing installed SDable App or other task's runtime was modified.
- Native About showed 0.0.1; download displayed its circular progress and installed
  0.0.2 while idle. The first post-download CUA observation could potentially launch
  a missing App, so that round alone is not used to prove automatic restart.
- Real Codex App / official ACP 1.6.0 ran `sleep 180` in an existing Discussion.
  Download completed with App PID 7015 still at 0.0.1 and the Update button retained.
  The repaired native confirmation showed the stop/save/restart message. Choosing
  No retained both App PID 7015 and tool PID 13236 plus the verified update package.
- Choosing Yes persisted Turn `turn:458662ce-b48b-4013-8a80-91d6bc8e8ee8` as
  interrupted/terminal, but installation refused with
  `update postponed: managed work has not settled`. Exact snapshot subcounts were
  not logged at that instant. The yielded tool survived until near its natural
  completion; interrupted Turn/Action is not proof of Provider child termination.
- Explicit retry later succeeded. A prestarted read-only process observer recorded
  version 0.0.2, then old PID 7015 disappearing, then new PID 14832 appearing at the
  correct bundle path. No CUA observation, activation or launch occurred between
  the Yes click and that complete process sequence. Only then did CUA verify the
  project and same Discussion history. SQLite retained both interrupted Turns and
  the same Session/provider identity across restart.
- The App was normally quit and absence of its process/tool verified without a
  subsequent CUA observation. The local update HTTP server was stopped and the
  native window explicitly handed back to the coordinating task.

The transient refusal has a bounded Core reproducer: terminal Turn/no active Turn
plus pending receipt still leaves its Action Active until reconciliation. The
shared stop wait now invokes existing per-Session reconciliation before returning;
its failure propagates and the final active snapshot is preserved. The actual
failed sample's subcounts were unavailable, so this causal explanation remains
separate from a claim to have captured them in that native run.

## Receipt reconciliation native repeat (2026-09-10)

Remaining limitation: the Provider-owned yielded terminal PID remained listed by
`ps` when the updated App restarted. This run does **not** establish complete busy-work
termination, despite successful Turn/Action settlement and installation.

- Both isolated Apps were rebuilt from `f62283ef` (including `32d22516` receipt
  reconciliation and reviewed opt-in debug diagnostics). Version 0.0.2 archive:
  SHA-256 `bf828690853647a2721da05d212505bc8e5ecaa7f7694cf08f6ffe390cc2dd13`,
  61,794,287 bytes. Both archive/trusted-comment signatures verified. Each App
  contained 1,199 notices files, with identical per-file hashes between versions.
- An earlier preparation Turn was cancelled because sandbox launch exited 134 and
  CUA subsequently launched the App without the diagnostic environment. That Turn
  is excluded from update proof. The next App was launched outside the sandbox
  with explicit tracing, and its PID was observed before any CUA access.
- Actual successful-run App PID: 84687. Provider `sleep 180` PID: 89955, PPID:
  87885. Connector/app-server identity and process-group IDs were not captured;
  the parent number alone is not evidence of its executable identity.
- Same Discussion Session:
  `session:54a5c162774f8f9b8f9a1c39748282cf88967342bedbf030e7788eb7105b0094`;
  Provider Session `01a08690-b623-7d91-a974-95875b42ed48`; Provider Turn
  `01a08918-c51e-7411-ba01-6000481edf9a`; exec session 16399. The provider yielded
  `write_stdin` through cell 2; its wait returned `aborted by user after 5.3s`.
- Download completed while busy and retained the Update button. Native Yes was
  clicked once. At Unix ms 1789006550527, the actual snapshot selected one Turn
  and one Active Action, no Runtime binding, and zero Host executor processes.
  At 1789006550557, Turn `turn:447691ff-7cf7-4aa5-bb8f-85920d92dcc6` persisted
  interrupted/terminal. At 1789006550588, the final snapshot selected no active
  Turn/Action/Runtime and zero Host executor processes. Action
  `action:84687:1789006493163:1` subsequently read as cancelled from persisted data.
- A process/version observer started before Yes. At 1789006554658 the installed
  version was 0.0.2 with old PID 84687; at 1789006554997 it observed new PID 90041
  at the installed bundle path, old PID absent, and version 0.0.2. No UI observation
  or launch was performed between Yes and that result. This was the first install
  attempt of this run, with no retry.
- **PID 89955 remained listed by ps at the new-App observation.** The observer
  did not retain raw stat/command/PGID rows, so this does not distinguish execution
  from a zombie or prove tool termination. Zero Host executor count does not cover
  Provider-owned tools. Its later absence after rehearsal
  exit does not establish how or when it ended, and is not update-stop evidence.
- Only after independent restart proof did CUA verify the same project and all
  four Discussion inputs/history. App was then quit normally, external process
  absence verified, HTTP service stopped, and the native window handed back.

Local ignored evidence: `.runtime/app-update-rehearsal/final-build-evidence.json`,
`final-restart-process-evidence.json`, `final-session-evidence.json`,
`final-provider-tool-evidence.json`, and `native-final.log`. Snapshot records use
same-selected-row samples within each domain; they are not a cross-domain atomic
snapshot. Executor PIDs are explicitly supplemental, and failed reads remain
unknown. Control-plane tests: 36 passed, including diagnostic error semantics.

## Agent tool stop boundary investigation (2026-09-10)

See [agent-tool-stop-investigation.md](agent-tool-stop-investigation.md). Real
unmodified ACP graceful stdin closure removed two precisely observed yielded
sleep processes before connector exit, without cleanup signals. Ordinary
session/close left both alive in the sampled interval. Version-pinned upstream
source also shows terminal termination discards local kill errors and marks exit
without awaiting reap, so protocol success plus empty inventory cannot establish
the required failure-safe completion contract. No product fix or new native update
proof is claimed; previous failed/limited evidence remains intact.

## Bounded direct connection closeout (2026-09-10)

Implemented from integrated base `2add34f8` in isolated
`/private/tmp/sdable-macos-update-stop-closeout`. This is a narrower executable
improvement than arbitrary Provider tool cleanup:

- The ACP process owner outlives Session/server/provider caches. Last Server
  release sends EOF; the retained owner waits the actual Child instead of losing
  it during invalidation/replacement. Session close waits its protocol response
  and retains registration on rejection.
- Confirmed exit and update reuse the same connection shutdown after domain
  settlement, send EOF to all owned connections before waiting, share a bounded
  deadline, and retain delayed connections for retry. First abnormal exit rejects
  the operation; an explicit retry can report that same Child reaped after the
  already-reported failure. This is not presented as graceful Provider cleanup.
- The existing exit snapshot includes unclosed connections. The update confirmation
  branch therefore retains the package when such resources remain. A connection
  registration fence spans the update boundary, including the interval after
  cleanup and before installation. Exit cancellation cannot release an update fence.
- No persistent receipt protocol, ever-used lock, process scan, Provider/Core fork,
  global installation change, GUI, real model experiment or update rehearsal was
  added. Cross-restart unknown resources and arbitrary independent descendants
  remain outside the proof; restarting the App is not cleanup evidence.

Validation: Agent runtime suite 47 passed, 12 explicitly gated live tests ignored;
two additional local tests then covered no-active-Turn confirmation and a busy
stdin writer. Final targeted process/connection groups (10 tests) were rerun after
retirement/deadline review. Control-plane tests 38 passed; control-plane contract
checks 10 passed. Initial
fixture identity omissions were fixed. The first sandboxed runtime test invocation
also denied existing loopback MCP sockets; the affected suite then passed with
local socket permission. OpenSpec strict validation, Scenario coverage catalog,
source-size and whitespace checks passed. No unrelated full release suite rerun.
