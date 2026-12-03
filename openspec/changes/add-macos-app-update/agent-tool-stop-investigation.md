# Agent tool stop investigation — 2026-09-10

Historical investigation basis: the findings below precede the limited connection
closeout recorded in `verification.md`. That closeout implements waited direct
ACP child shutdown; it does not resolve the upstream arbitrary-tool guarantee.

Complete stop remains **unproved and unfixed**. No connector derivative or product
behavior change was made: a connector derivative that only wraps the current
acknowledgement cannot turn it into a reliable OS-exit result.

## Scope and authority

Worktree `3df5/harness`, branch `codex/agent-tool-stop`, base
`51098b45bac13610e2c53803ca8791098e00d7ac`. Old rehearsal evidence is unchanged.
Current `agent-conversation` Requirements for capability negotiation, ordinary
Turn Stop and Session isolation still apply. The active `app-update` Requirement
“安装复用应用停止权威” is not promoted or weakened by this investigation.

The smallest owner of the actual process kill/wait/error is Codex's local
`ExecCommandSession`, below the connector. The connector owns the app-server
connection/thread identity; SDable Host owns the app stop/install fence. A higher
layer must not infer a stronger process guarantee than the lower layer provides.

## Real unmodified ACP experiment

Installed `@agentclientprotocol/codex-acp` 1.6.0 bundle SHA-256:
`c34eb3d94ea1843e0f50dddd0fa6ed92a5964cc93632d01f6956eef4831e234d`.
The experiment used the supplied Codex 0.153.4 executable, two gpt-6-astra/low
Sessions, terminal:false, normal inherited configuration, and no transport proxy.
No CODEX_HOME/config/auth changes were made. Inherited configuration also launched
MCP/helper descendants. The observer recorded only descendants while their
ancestry to the experiment connector was intact, with PID, PPID, PGID, state,
birth and command. It did not store a whole-machine process dump.

| Identity | Session A | Session B |
| --- | --- | --- |
| Provider Session | 01a0894c-4085-7541-97a8-f697d30cd6db | 01a0894c-7901-7050-b48f-33cb46651a4f |
| Command | sleep 181 | sleep 182 |
| OS PID / PGID | 82294 / 82294 | 84131 / 84131 |
| PPID (app-server) | 80126 | 80126 |
| Observed state | Ss | Ss |
| Birth (local time) | Sep 10 11:11:20 2026 | Sep 10 11:11:33 2026 |

ACP tool command/cwd plus the unique command and direct-child OS sample bind the
identities. OS PID, protocol processId and yielded exec session ID are distinct.

- `session/close(A)` returned `{}` at Unix seconds 1789009896.9140081.
  At 1789009897.9589288 **both** sleeps still existed in state Ss. Closing A did
  not clean A's yielded terminal or stop B within this observation interval.
- Connector stdin closed at 1789009897.959807. Both sleep identities were absent
  at the first subsequent sample, 1789009898.072225 (112 ms later).
- Connector PID 79733 first appeared exited with code 0 at 1789009899.971125.
  All sampled owned descendants were absent before the cleanup stage. No cleanup
  signal was needed or sent. These observations precede any CUA use; no GUI was used.

This proves a graceful success path for these finite commands through the real
connector. It does not prove generic failure handling, unobserved short-lived
children, arbitrary detached descendants, or native update/restart integration.

Local ignored artifacts: `.runtime/agent-stop-probe/probe.py`, `wire.jsonl`,
`owned.json`, `summary.json`, `stderr.log`, `design-review.md`. Inherited helper
command arguments in local evidence should not be published without review.

## Why neither existing close nor a thin derivative proves complete stop

The installed official bundle has no external app-server endpoint option:
`startCodexConnection` (line 22069) spawns CODEX_PATH with `app-server` or the
bundled CLI. Its initialize metadata and registered extension handlers expose no
complete-stop capability. CODEX_PATH is an executable override, not access to
the owned connection. Introducing a proxy would itself add a new adapter.

`session/close` calls `thread/unsubscribe` after cancelling/waiting for the prompt
(bundle lines 27357 and 30924). Connector stdin close forwards EOF and schedules
a single-PID kill after two seconds (32891). Exit 0 is insufficient as an error
contract even though this experiment succeeded.

Version-pinned official source evidence:

1. [app-server shutdown](https://github.com/openai/codex/blob/3d2ee51ca2d5db578f328aa75e20aa22c0197c9a/codex-rs/app-server/src/lib.rs#L1178)
   waits cleanup, but finally returns Ok. The
   [thread processor](https://github.com/openai/codex/blob/3d2ee51ca2d5db578f328aa75e20aa22c0197c9a/codex-rs/app-server/src/request_processors/thread_processor.rs#L1246)
   logs background-task timeout and thread shutdown submission/timeout failures
   without propagating them as a failing exit result.
2. [background terminal clean/list/terminate](https://github.com/openai/codex/blob/3d2ee51ca2d5db578f328aa75e20aa22c0197c9a/codex-rs/app-server/src/request_processors/thread_processor.rs#L2362)
   uses the in-memory loaded thread; clean only submits an operation. List reports
   osPid:null. Terminate returns the local manager's boolean.
3. [terminate_process](https://github.com/openai/codex/blob/3d2ee51ca2d5db578f328aa75e20aa22c0197c9a/codex-rs/core/src/unified_exec/process_manager.rs#L1697)
   calls terminate_confirmed and can then remove the process-store entry.
4. [terminate_confirmed](https://github.com/openai/codex/blob/3d2ee51ca2d5db578f328aa75e20aa22c0197c9a/codex-rs/core/src/unified_exec/process.rs#L240)
   calls the local handle's synchronous terminate, actively signals exited state,
   and returns Ok without awaiting the local wait/reap task.
5. [request_terminate and terminate](https://github.com/openai/codex/blob/3d2ee51ca2d5db578f328aa75e20aa22c0197c9a/codex-rs/utils/pty/src/process.rs#L220)
   discard the kill result (`let _ = killer.kill()`), abort I/O tasks and drop the
   wait task handle without awaiting it. Lock failure also has no failing result.

Thus `terminated:true` plus an empty subsequent list can reflect the manager's
synthetic state rather than confirmed OS exit. Repeated empty lists or a delay
cannot restore the discarded failure information. This is source-level evidence
of a missing guarantee, not a claim that the successful sleeps failed to exit.

## Required next boundary decision

A connector derivative that only wraps these acknowledgements must not claim to
fix this. A reliable completion receipt needs the actual process owner to await kill/wait and propagate failure,
or an independently justified owned-process observation boundary. Neither was
implemented or authorized as a broader substitute here. Do not silently fork
Codex Core, patch the user's installed package, or add a whole-machine killer.

Any eventual solution must also inspect Provider-owned background work **before**
the unconfirmed automatic-install path. Currently the app snapshot covers
Turn/Action/Runtime/Host finite processes; a completed Turn can leave a yielded
terminal. `confirmed=false` must retain Update and require confirmation rather
than silently killing that work. Unknown/unsupported inspection must not mean idle.

Remaining checks include preparation/close interleavings, owned-thread lifetime,
connection isolation, shared deadlines, partial failure/retry without new Prompt,
other Providers' explicit unsupported semantics, independent review of a fixed
implementation, and native busy update with pre-Yes OS observation. None is marked
complete by this investigation.

## Bounded final official capability check

No additional model experiment or installation was performed. The following
checks do not claim to exhaust future official capabilities.

### Completion events do not add an independent wait witness

The real local exit receiver does exist internally: unified_exec/process.rs
lines 382–392 waits `exit_rx` and updates process state. But
[spawn_exit_watcher](https://github.com/openai/codex/blob/3d2ee51ca2d5db578f328aa75e20aa22c0197c9a/codex-rs/core/src/unified_exec/async_watcher.rs#L165)
waits the shared cancellation token and output-drained notification (184–185),
not that receiver directly. `terminate_confirmed` can trigger the same token via
`signal_exit`, and aborting the output task runs OutputTaskGuard::drop, which
signals output closure. The watcher can therefore emit completion independently
of the real wait result. Its missing exit-code fallback is -1, not an OS witness.

The watcher calls ToolEmitter, whose
[emit_exec_end](https://github.com/openai/codex/blob/3d2ee51ca2d5db578f328aa75e20aa22c0197c9a/codex-rs/core/src/tools/events.rs#L563)
emits the canonical CommandExecution completed item. App-server
[ItemCompleted handling](https://github.com/openai/codex/blob/3d2ee51ca2d5db578f328aa75e20aa22c0197c9a/codex-rs/app-server/src/bespoke_event_handling.rs#L1126)
forwards that item; it does not independently await OS reap. Deprecated raw
ExecCommandEnd and canonical item/completed are not two independent proofs.
Dropping the wait task handle detaches the task so it can continue reaping;
this investigation does **not** claim that dropping it cancels reap.

Generated 0.153.4 `ProcessExitedNotification` is explicitly the final notification
for `process/spawn`, keyed by its client-supplied connection-scoped processHandle.
`CommandExecResponse` is the final response for `command/exec`, with its own
connection-scoped processId. Neither is a query or completion subscription for
an Agent-created unified-exec background terminal. Those IDs cannot be substituted.

### PID and query limit

The background list implementation explicitly assigns os_pid:None; null is not
an OS lookup failure in the experiment. The core BackgroundTerminalInfo projection
contains call ID, process ID, command and cwd, but no OS PID. Its
[allocate_process_id](https://github.com/openai/codex/blob/3d2ee51ca2d5db578f328aa75e20aa22c0197c9a/codex-rs/core/src/unified_exec/process_manager.rs#L436)
uses a random identifier in 1,000..100,000 outside deterministic tests. The reviewed
background-terminal schemas expose clean/list/terminate, without a separate
real-exit status query or birth-bound PID route. The historical item exitCode
shares the completion limitation above. No supported missing bridge was found
in these inspected interfaces; no inference from command strings is proposed.

### Latest stable source comparison and provenance

GitHub's latest stable release at the time of this check was
[0.154.0](https://github.com/openai/codex/releases/tag/rust-v0.154.0), published
2026-09-09T22:35:38Z. Its release notes did not establish this fix. Direct source
comparison found the two critical files byte-identical to 0.153.4, and its
thread background list still assigns os_pid:None. No claim is made about an
unreleased branch, and the user's executable remains 0.153.4.

Official annotated tag objects were dereferenced using GitHub's API:

- rust-v0.153.4: tag 042fb41b7c813ac7999105e886b2b7aa715b5081 → commit
  3d2ee51ca2d5db578f328aa75e20aa22c0197c9a.
- rust-v0.154.0: tag 36eab01061df3cde5f95ec20a526777b430091ba → commit
  6b9826e3aa83b1a5947db50f4332cb9c65f1b340.

An independent review reported different source line numbers. The disputed
files were downloaded again from the immutable 0.153.4 commit and compared with
the original raw tag downloads; both were identical. Links above use that commit
and actual physical source lines. The origin of the reviewer's differing bytes
was not established here:

| File | Physical lines / anchor | SHA-256 |
| --- | --- | --- |
| core/src/unified_exec/process_manager.rs | 1747 / terminate_process 1697 | b6b045843b5ff128a6e98ca8be271e6e0575bc6b4adfedbf9ead843e4119d3ed |
| core/src/unified_exec/process.rs | 648 / terminate_confirmed 240 | 16afe0baec9f7af56dfb1d54deb3244e8763f258ce853ab586945cebef50b4a1 |
| utils/pty/src/process.rs | request_terminate 221 | f6dca08eec90266e43c7bebe9d1e651611d8d074614bae9df707c11c1c64d71c |

The final two file hashes are also identical in the downloaded 0.154.0 source.
Raw files and tag/release API responses remain in local `/private/tmp/sdable-*`
artifacts. Differing page bytes cannot silently replace this source basis.

### Minimal failure-safe product behavior to consider (not implemented)

The coordinator must decide the remaining release scope. A bounded safety change
could retain the downloaded package and Update action whenever Provider background
work is active or unknown, require explicit confirmation before stopping it, and
reject installation with a concrete error when complete stop is unprovable.
Ordinary Turn cancellation must keep its present scope. Explicit retry may inspect
again but must not rerun a Prompt or silently claim success. This would be a safe
refusal path, **not** completion of the requested tool cleanup or native busy update.

Documentation validation: OpenSpec strict validation for add-macos-app-update,
Scenario coverage catalog validation, and git diff whitespace checks passed.
There are no product implementation tests because no product code was changed.
