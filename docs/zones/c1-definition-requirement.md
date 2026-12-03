# C1 — Definition, OpenSpec and Requirement

Status: active authority contract; confirmed Contract writeback, OpenSpec
Definition validation and Change-owned Requirement projection are implemented

## Purpose

Own the semantic contract of a Change while keeping OpenSpec as the Current
Spec authority and preventing a second sdable definition format.

## Owns

- exact Spec addressing on the selected destination ref;
- Human-readable Contract, selected Principles and proposed Spec scope;
- Change-owned Requirement instances projected from validated OpenSpec deltas;
- controlled OpenSpec delta creation for additions, edits and removals;
- Draft revision, review observations, approval and frozen execution contract;
- destination branch selection and approval-time freeze.

## Does not own

- OpenSpec archive semantics, which remain delegated to the version-locked CLI;
- workspace Git allocation (`M1`) or Agent execution (`X1`);
- Human Accept (`A1`); Draft approval is a different decision.

## Inputs and outputs

Create/edit commands consume exact Current Spec observations and Human-authored
Draft content. Chat must present the complete Contract and proposed Requirements
in a fixed confirmation surface before Core writes the exact Contract into the
Draft. OpenSpec validation then emits zero or more delta Specs, whose official
JSON Requirement content is wrapped as Change-owned instances. Freeze emits an
immutable contract basis used by subsequent Attempts. Any post-review edit
increments the Draft revision, clears generated Requirement instances and
invalidates the prior Definition.

## Invariants and recovery

- Current Specs are read from `openspec/specs` on the destination ref.
- Proposed semantic changes use official OpenSpec structures and allowed
  cascading behavior. sdable does not bypass a required Change creation.
- One Sdable Change owns one OpenSpec Change directory and may contain zero or
  more delta Specs. A Requirement identity is unique only inside its owning
  Sdable Change; Spec names, headings and content fingerprints are source
  metadata rather than identity.
- Drafts expose no Requirement instances before a Definition validates. The
  same Requirement content projected in two Changes creates two distinct
  internal instances.
- OpenSpec capability is version-locked and probed before command admission.
- Approval cannot target an unresolved or changed destination basis.
- Empty Spec or Principle collections are valid Project states.

## Projection obligations

Expose the confirmed Contract, Current versus proposed delta, exact projected
Requirements, Principles, Draft revision and stale-review status. Do not
present Agent review as Human approval.

## Required failure tests

Missing Spec, no Specs, no Principles, malformed/unsupported OpenSpec content,
CLI capability mismatch, concurrent Draft edit, changed destination ref,
deleted Principle, multi-Spec proposal and rejected OpenSpec cascade.
