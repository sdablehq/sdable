# Sdable Product Principles

Status: active product direction; implementation not implied

## North Star

The best way to build Sdable should be structurally the same as the best way
for Sdable to govern change in any other project. Sdable's own development is
its primary reference workload and its continuing falsification test.

Sdable exists to help Human- and Agent-produced change become project fact
through confirmed intent, exact material basis, managed execution,
reproducible Evidence, a reviewable Candidate and explicit Human Accept. It
does not optimize commit, tag, Agent-call or line-count volume as ends in
themselves.

## Authority before automation

- Human owns intent, Definition confirmation and final Accept.
  项目托管仅在 Human 明确开启所展示的委托范围后，代为提交符合该范围的启动和验收请求。
  每次验收仍由原 owner 固定精确依据并完成全部后置条件；记录区分实际人工决定与委托执行。
  委托不替代 Definition 确认，不回答人工 blocker，不扩大原生权限，也不将 CR 或未验证 R 改为通过。
- OpenSpec owns confirmed behavior; Git owns source and material identity.
- Sdable Core owns the governed lifecycle. Agents and UI surfaces may propose,
  execute and project, but may not become additional authorities.
- Automation should remove Human information transport and mechanical work. It
  must not remove or infer a Human decision.
- Agent output, passing checks and available Evidence do not by themselves
  establish Candidate, Ready, Human Accept, Commit or Release.

## Safe amplification

- Agents may amplify execution capacity, but they may not amplify unconfirmed
  product meaning.
- Parallel execution requires explicit identity, immutable basis, ownership,
  isolation, reconciliation and recovery boundaries.
- One business fact has one authoritative owner. Concurrent Agents consume
  contracts rather than independently reproducing lifecycle rules.
- Candidate formation should be highly automated; Accept remains explicit.
- Throughput is measured in accepted, reproducible vertical capabilities, not
  in generated code or repository activity.

## Bundle uninstall commit and cleanup

- Bundle uninstall requires confirmed absence of running-resource occupancy.
  Installation material cleanup does not grant permission to stop a run or
  delete project data, captures or history.
- Before the authoritative removal commits, failure preserves the complete
  prior installation. Destructive material cleanup begins only after that
  commit.
- The Registry atomically removes the active installation identity and records
  the exact material still owed cleanup. Once removal commits, the Bundle stays
  uninstalled even if physical cleanup fails or is interrupted.
- Remaining material cannot become an active installation again. Recovery
  continues the same owned cleanup operation; it does not infer rollback from
  a failure response or restore a partially deleted directory.
- Normal conditions must support complete cleanup in one execution. Interrupted
  or failed cleanup remains visible and retryable, including after restart;
  retry never uninstalls a subsequently installed version.
- Report physical cleanup complete only after its effects and completion record
  are confirmed. This promises consistent, recoverable behavior within the
  supported failure model, not unconditional filesystem success.
- The confirmed direction is specified in the
  [Preview Bundle Change](../../openspec/changes/guard-preview-bundle-uninstall/specs/managed-component-delivery/spec.md).
  It does not itself promote Proposed behavior to Current or imply acceptance.

## Development as product evidence

- A core capability should first prove useful while developing Sdable itself.
- Friction encountered in real Sdable Changes takes priority over speculative
  platform abstractions.
- A self-change that Sdable cannot identify, execute, recover, replay or prove
  exposes a product-model gap; hidden manual repair is not evidence that the
  model already covers it.
- Moving a manual step into Sdable requires a current producer, authority,
  consumer, lifecycle, failure mode, recovery path and end-to-end acceptance
  route.
- Concrete observable behavior derived from these principles must still enter
  OpenSpec through the applicable Change and Scenario coverage. This document
  does not make that behavior Current.

## Progressive self-governance

Self-governance is established incrementally:

1. **Manual-governed** — Human, OpenSpec, Git and external development tools
   preserve the authority boundaries.
2. **Sdable-assisted** — Sdable owns the supported Change, Workspace, Attempt,
   Evidence and Candidate steps, while unsupported steps remain explicitly
   external or manual.
3. **Sdable-governed** — Sdable manages execution, failure, recovery, replay
   and evidence from confirmed intent through Candidate; Human still owns
   Definition confirmation and Accept.

The active reconstruction is manual-governed. It does not use the retired
self-governance daemon or historical managed records as authority. A workflow
must not be presented as self-governed until the current product actually owns
and proves every claimed boundary.

## Deferred product directions

[First-party Agent capability](first-party-agent-direction.md) is a long-term
product direction: provide a low-friction default execution experience, develop
an execution kernel that can evolve with Sdable, and evaluate a paid service
while retaining external Agent choice. Engineering work is deferred;
this record selects no kernel, model provider, pricing or delivery schedule.
It does not authorize runtime changes or alter governance authority.

## Direction test

A proposed capability belongs in Sdable when it makes a Human- and
Agent-produced change more clearly defined, more safely executed, more
recoverable, more reproducibly proven or more correctly accepted. Otherwise it
should be deferred until a concrete governed workflow needs it.
