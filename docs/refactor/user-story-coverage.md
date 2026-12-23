# TraceCell User-Story Coverage

Status: active construction and acceptance closure matrix

This matrix checks the reconstruction as a complete Human journey. It maps each
observable path to one authority owner, its non-authoritative composition and
the failure/recovery proof required before that path may be claimed complete.

## End-to-end matrix

| Journey | Authority owner(s) | Product composition | Required failure/recovery proof |
| --- | --- | --- | --- |
| First launch with no Projects | Z00 | Q1, H1, U1 | Independent Project Library opens directly; no account gate, placeholder Board or Change UI is shown |
| Add a Project from inside the product | Z00 | H1 native folder picker, U1 consent | Picker cancel, denied path, duplicate/aliased folder, restart during initialization |
| Add by drag/drop and initialize missing Git | Z00, M1 | H1, U1 | Unsupported item, permission failure, failed Git init, existing history preserved |
| Remove sdable management | Z00, M1 | H1, U1 | Per-Project bounded left swipe and keyboard equivalent reveal confirmation; retried cleanup and proof source files/repository history remain |
| Reopen/switch an existing Project | Z00 | Q1, U1 | Selection enters only that Project's Board; Back to Projects returns to the independent Library; missing/unavailable folder stays visible with recovery; no automatic unregister |
| Connect/configure an Agent | S1 | H1 credentials, Q1, U1 | Invalid credential or unavailable adapter is reported when a real turn is attempted; conversation history remains visible |
| Create a provider-neutral New Session | S1 | Q1, U1 | Scope/origin are explicit; title is formed from the first Human message and persists across restart |
| Agent turn fails while viewing work | S1 | Q1, U1 | Inline runtime error; title/transcript and Board/Specs/Evidence facts remain readable; retry needs no reconnect ritual |
| Create a Change from one or more Specs | C1 | Q1, U1 | No Specs, unresolved address, changed destination basis, unsupported OpenSpec capability |
| Create/edit a Spec through controlled OpenSpec behavior | C1 | H1 process, Q1, U1 | Officially forbidden action remains forbidden; required cascading Change is created |
| Work in a Project with no Specs or Principles | C1 | Q1, U1 | Purposeful empty states; no fabricated defaults or blocked project entry |
| Select destination branch and edit Draft | C1, M1 | Q1, U1 | Missing/advanced ref, dirty/untracked blocking marker, concurrent edit and stale prior review |
| Ask Agent to review Draft | S1, C1 | Q1, U1 | Agent comments do not approve; Human edit increments revision |
| Human approves Draft | C1 | Q1, U1 | Stale revision/basis rejected; approval freezes exact execution contract |
| Allocate managed checkout | M1 | H1, Q1, U1 | Clean isolated `.sdable/worktree` allocation, branch collision, path escape, partial allocation, explicit restart recovery |
| Start or resume Mainline | S1, X1 | Q1, U1 | No auto-resume after restart; explicit resume failure; unavailable Agent |
| Start Sidecar while Mainline exists | S1, X1 | Q1, U1 | Both may work; the new Session receives bounded peer activity and conflict-avoidance guidance without a hard write block |
| Navigate Change conversations | S1, X1 | Q1, U1 | Every Change stays listed; five sessions show by default; Change and session order is draggable and locally persistent |
| Archive one conversation | S1 | Q1, U1 | Disabled during a running turn; disappears from session lists; stored history remains; no restore surface |
| Stop All | S1, X1 | Q1, U1 | Live sessions stop, stored history remains, Change exposes `Await Run` and `Run` |
| Delete unfinished Change | K0, X1 | Q1, U1 | preserve plan, clear execution, fail before Cancelled |
| Restart during writable execution | K0, S1, X1, M1 | H1, Q1, U1 | Host effects remain pending for explicit recovery, stale effect settlement is fenced, no session auto-resumes |
| Agent submits Evidence | E1 | Q1, U1 | Missing/corrupt payload, duplicate/partial batch and exact basis binding |
| Inspect Evidence | E1 | Q1, U1 | Text/code/image dialogs; unavailable payload typed; viewing changes no state |
| Material or Requirement basis changes | C1, M1, E1, P1, W1 | Q1, U1 | Old Evidence remains historical but projects as absent for the new basis |
| Seal Candidate | P1 | Q1, U1 | Partial Requirement satisfaction remains Running; no extra completion state |
| Form Ready | R1 | Q1, U1 | Only fully satisfied Candidate forms Ready; no Human Review stage or pass copy |
| Human visually reviews Ready | none | Q1, U1 | Reading diff/Evidence is inert and persists no review-complete state |
| Human requests Rework | W1 | Q1, U1, S1 Chat | Immutable predecessor and receipts preserved; successor path explicit |
| Human Accepts | A1 | Q1, U1 | Exact Ready/Candidate CAS, double Accept idempotency, clear progress |
| Destination is dirty or advanced at Accept | A1, M1 | H1, Q1, U1 | Compare with frozen destination head; Human-directed recovery; never auto-stash/discard or silently retarget |
| OpenSpec/Git integration partially fails | A1, K0 | H1, Q1, U1 | Official OpenSpec validation blocks invalid Changes before Accept; receipts locate later boundaries; restart-safe retry; progress offers `Rework` |
| Accept succeeds | A1 | Q1, U1 | Postconditions verified before Done; cleanup failure stays inspectable |
| Open terminal Change | A1, M1 | H1, Q1, U1 | Exact retained material or typed missing-material failure |
| Return terminal Change to Draft | A1, C1 | Q1, U1 | Creates a successor Draft; terminal record is not rewritten |
| Configure first usable Project | Z00 preference | Projects intake, Q1, U1, S1, Services | After Project entry: supported process-local Node and one connected preferred Agent are required; Service is deferrable; readiness completion is one application-scoped flag and does not regress when configuration later changes |
| Switch language | none | U1 | Every product-owned string switches; source/database content does not |
| Use reduced motion/transparency | none | U1 | Information and focus remain; only nonessential motion/translucency changes |
| Use Dark after Light confirmation | none | U1, T1 | Token parity and contrast; no semantic or layout fork from confirmed Light |

## State coverage

| Stage/condition | Entered by | Human actions | Exit/recovery |
| --- | --- | --- | --- |
| Draft, Running, Ready | explicit confirmation | Delete execution and retain plan in Cancelled | all Sessions and execution contents cleared; failure retryable |
| Done | Delete or Remove request | refuse before cleanup | UI hides both actions |
| Cancelled | explicit confirmation | Remove retained plan | record and incoming references removed |
| Draft | Change creation or terminal successor | edit, Agent review, approve | approval creates frozen Attempt; edits invalidate prior review observation |
| Running | approved Attempt begins execution or failed-Accept Rework returns | Chat, Run/Stop, Sidecar, inspect work | Candidate/Ready fold, Stop All to `Await Run`, or allowed recovery |
| Running / Await Run | Stop/Stop All settlement | Run, Delete | explicit Run resumes; Delete clears execution and retains plan |
| Ready | R1 derives eligibility from sealed Candidate | inspect, Accept, Rework | A1 integration, W1 Rework or basis invalidation |
| Done | verified A1 completion | Open, Return to Draft | terminal stays immutable; Return creates successor |
| Cancelled | successful Delete cleanup | Open, Remove, Return to Draft | plan remains readable; Return creates successor |

## Pre-construction omission audit

The earlier large refactor documents correctly described the product direction
but left several implementation responsibilities implicit. This decomposition
closes them as follows:

| Previously implicit or missing | Closure |
| --- | --- |
| Agent sessions appeared as an unnumbered construction segment | `S1` now owns connection, conversation identity, transcript, archive and connectivity retry |
| Agent collaboration and effect recovery were conflated | `S1` owns Session facts; `X1` owns bounded peer guidance and execution condition; `K0` fences Host effects |
| Project selection mixed registry authority with native picker UI | `Z00` owns registration; `H1` owns picker/reveal capabilities |
| Board/Detail/Chat joins had no rebuildable contract | `Q1` owns non-authoritative projections and cross-view consistency |
| UI/i18n/Guide/theme obligations were only a construction list | `U1` makes them one testable surface package gated by Figma confirmation |
| Build checks could be mistaken for live desktop proof | `T1` separates build evidence from native, Git/OpenSpec, visual and restart proof |
| OpenSpec behavior lacked a visible compatibility gate | `C1` requires a version lock, capability probe and official `validate --json` result; `A1` verifies archive postconditions |
| Host effect fencing looked like Agent write permission | `K0` fences effect settlement; Agent coordination remains advisory and UI appears only for an actual Human choice |
| Human review risked becoming a hidden lifecycle state | R1/U1 explicitly make viewing inert; only `Accept` advances acceptance |

## Remaining gates, not missing product decisions

- The [construction plan](construction-plan.md) records confirmation of the
  Light design. Native visuals, motion and interaction still require a running desktop review.
- Exact dependency and OpenSpec versions are engineering pins recorded in the
  clean manifests/lockfiles after current compatibility verification.
- Dark, exhaustive narrow-window and keyboard-focus work follows confirmed Light;
  they remain acceptance obligations, not reasons to fork the domain model.
