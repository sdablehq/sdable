# Scenario coverage

Status: Proposed; Wave 1 Core implementation and positive Host snapshot/smoke
verification complete, native adverse-state verification pending.

| Requirement | Scenario | Verification |
| --- | --- | --- |
| OpenSpec runtime identity is explicit and isolated | User global OpenSpec differs from Sdable runtime | `openspec::gateway::tests::isolated_command_owns_runtime_cwd_and_machine_state`; manifest CLI containment is enforced by the gateway; Host/native adverse-state execution remains pending |
| OpenSpec runtime identity is explicit and isolated | Selected runtime is unavailable | `openspec::gateway::tests::unavailable_or_non_absolute_runtime_fails_closed`; runtime status projection remains the existing delivery-fact projection |
| OpenSpec commands have one owning gateway | Feature operation uses the managed runtime | 40 focused Core tests passed; staged Host clean-workspace smoke and reusable snapshot tests passed |
| OpenSpec commands have one owning gateway | Agent project tool snapshot remains available | Snapshot resolution now consumes the nested package/tree identity; native Agent invocation remains pending |
| OpenSpec commands have one owning gateway | Historical direct execution path remains | Source scan found first-party `Command::new` in the Core OpenSpec module only in the gateway; packaging/test tooling remains out of scope |
| Runtime identity and command roots are exact | Manifest identity is incomplete or mismatched | Shared manifest parsing and bundle/staging checks validate package, version, Node floor, integrity and CLI entry |
| Runtime identity and command roots are exact | Nested worktree cannot select a parent root | JSON command root is canonicalized and compared to the requested worktree before consumption |

Evidence boundary: this Change does not upgrade the staged OpenSpec version, download a runtime, prove a native OpenSpec session, or promote Current.

Wave 1 commands and results are recorded in [verification.md](verification.md).
