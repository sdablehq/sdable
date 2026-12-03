# Control-plane test matrix

This matrix is the acceptance surface for the four runtime control planes. A live-test friction is considered cross-module only after the owning module's internal and external rows pass. `release` rows run in `pnpm check:release`; `live` rows require the named local dependency and never become silently passing placeholders.

## Session

| ID | Boundary | Scenario | Proof | Gate |
| --- | --- | --- | --- | --- |
| S-I1 | Internal | one Session identity has one writer; duplicate starts reuse or reject | Rust SessionController/runtime tests | release |
| S-I2 | Internal | restart rebuilds authoritative Session projection and preserves transcript | Rust session recovery tests | release |
| S-I3 | Internal | empty Change Chat, Board action, and Detail action use one primary-flow entry | `tests/contracts/chat-governance.test.ts` | release |
| S-E1 | Codex | resume a real app-server thread, stream a turn, cancel, reconnect; keep native Goal disabled until SessionController owns its automatic continuations | `pnpm check -- agent-adapters` protocol doubles; real Codex dogfood run | release + live |
| S-E2 | Claude | connect, enter Plan/read-only mode for Draft, invoke the shared ToolGateway, stream, cancel, reconnect | adapter and Runtime Host bridge tests; authenticated Claude live run | release + live |
| S-E3 | ACP / DeepSeek profile | ACP v1 initialize, session new/resume/close, stdio MCP ToolGateway, normalized reasoning/plan/tool updates, fail-closed permission, prompt and cancel | `pnpm check -- session-runtime`; `pnpm check -- session-runtime-live` | release + live |
| S-E4 | Provider capability | Codex alone advertises native Goal; no adapter enables it until the shared SessionController can own and project provider-started continuation turns | capability contract test | release |

## Change

| ID | Boundary | Scenario | Proof | Gate |
| --- | --- | --- | --- | --- |
| C-I1 | Internal | Draft → Running → Ready → Done and Cancelled transitions reject invalid revisions | Core authority tests | release |
| C-I2 | Internal | one primary scenario per current Stage; an existing Mainline is reused | Session/Change-context tests | release |
| C-I3 | Internal | Plan confirmation is distinct from Operation progress and requires Human input | `tests/contracts/chat-governance.test.ts` | release |
| C-I4 | Projection | non-cancelled cards show four nodes; cancelled cards show an isolated Cancelled node; no history mode | `tests/contracts/change-detail-presentation.test.ts` | release |
| C-E1 | OpenSpec/Git | confirmed Contract materializes exact official OpenSpec JSON in a clean managed worktree | Definition integration tests and clean dogfood Change | release + live |
| C-E2 | Agent | Board/empty Chat start the same Draft flow; Approve & Run starts/reuses Mainline | desktop dogfood scenario | live |

## Preview

| ID | Boundary | Scenario | Proof | Gate |
| --- | --- | --- | --- | --- |
| P-I1 | Internal | lifecycle start/refresh/stop and capture ownership survive projection refresh | Rust Preview Runtime tests | release |
| P-I2 | Internal | accepted Reachability enters SessionContext; Agent captures require Requirement keys and rationale | Reachability store and Agent tool tests | release |
| P-E1 | Apple Containerization | two Attempts use distinct ports and worktree edits reach the bound service | `pnpm check -- preview-runtime-live` | live |
| P-E2 | Browser | target route captures a non-empty PNG while Preview interaction is locked and then restored | `pnpm check -- preview-browser` plus desktop visual review | release + live |
| P-E3 | Session ↔ Preview | Agent computer actions share one session, emit observations, and cannot admit Evidence themselves | Agent adapter/tool integration tests | release |

## Behaviour

| ID | Boundary | Scenario | Proof | Gate |
| --- | --- | --- | --- | --- |
| B-I1 | Internal | Spec and Principle projection has one authority source and stable fingerprint/revision | Core semantics tests | release |
| B-I2 | Internal | base Principles are always injected; optional Principles follow Change binding | prompt/session-context tests | release |
| B-E1 | OpenSpec | managed files may change with a Change and reread projects the official result | OpenSpec bundle/integration tests | release |
| B-E2 | Agent | Codex/Claude/DeepSeek receive the same minimal Behaviour envelope and controlled ToolGateway without re-entering derivable fields | session-context and provider bridge tests | release + live |

## Live sequence

Run the cheap ownership checks first, then external boundaries:

1. `pnpm check:release`
2. `pnpm check -- preview-runtime-live` on macOS 26 Apple silicon with managed Runtime assets ready
3. `pnpm check -- session-runtime-live` when the external ACP runtime is configured
4. Desktop dogfood: create a clean Draft, use the primary card, confirm Plan, Approve & Run, capture Preview, form Ready, and verify restart/reconnect before Human Accept

Rows marked `live` are explicit external gates. They must not be reported as passing unless the named provider or runtime was actually exercised; a skipped live row remains an unverified module boundary rather than an advanced cross-module friction.
