# Multi-Runtime Preview v1

Status: superseded by the project Service model. This document is retained as
historical design context; Runtime Target, Runtime Catalog and Runtime Profile
are not current product contracts.

## Decision

A Preview Runtime is not an Attempt. An Attempt owns one managed worktree and
may host several independently addressable Runtime Instances. Every instance is
identified by `(attemptId, targetId)`. `targetId` is stable project
configuration, never an array position and never inferred from a currently
visible window.

The first executable provider is Apple Containerization. Tauri, Electron, Android
and iOS providers must enter through the same Target, Instance, Provider and
Presentation contracts; they may differ in launch, readiness, interaction,
capture and stop implementations without changing Change or Attempt identity.

## Public model

### Runtime Target

A project-owned declaration of the surface and capabilities that must exist:

- `id`: stable identity within one Project;
- `surface`: `web`, `desktop` or `mobile`;
- `providerId`: registered Provider implementation;
- `requiredCapabilities`: render, input, logs, capture and platform features.

Targets are an ordered display collection but an identity-addressed protocol.
No command may select a Target by collection index.

### Runtime Profile

Provider configuration for exactly one Target. Common identity is
`(projectId, targetId, providerId)`; provider-specific configuration stays
behind the Provider adapter. A profile digest belongs to one Target, so changing
one platform does not invalidate another platform's setup qualification.

### Runtime Instance

The live or persisted binding of one Target to one Attempt:

```text
RuntimeInstanceRef {
  attemptId,
  targetId
}
```

The instance owns provider identity, state, presentation, endpoint or native
handle, process observations, logs, captures and the last typed failure. Two
instances in the same worktree must be independently startable, observable and
stoppable.

### Presentation

Runtime execution and UI presentation are separate:

- `embeddedWeb`: Detail can embed a loopback URL;
- `nativeWindow`: a real desktop window is launched and Detail projects its
  identity, status, logs and captures;
- `deviceSurface`: an emulator, simulator or attached device surface is driven
  by a platform provider.

The Detail surface selects a Runtime Instance and renders the presentation the
Provider reports. It does not assume every Runtime has a URL or iframe.

## Layers

1. **Core contract** owns Target and Instance identity, validation, persistence,
   lifecycle state and restart reconciliation.
2. **Runtime Catalog** resolves a Target to Provider packages and capabilities.
3. **Preview Controller** serializes commands and activity leases per Runtime
   Instance, persists state and emits projection invalidations.
4. **Provider adapter** implements `probe -> prepare -> start -> observe ->
   operate -> capture -> stop -> remove` for one Provider.
5. **Presentation adapter** maps the Provider's output to embedded Web, native
   window or device UI without writing lifecycle state.
6. **Detail projection** lists instances for the selected Attempt, preserves an
   explicit `targetId` selection and delegates every action with that identity.

## Incompatibility boundary

The Docker/Compose schema and commands are removed, not migrated. Stores written
with the retired schema are rejected as incompatible and require a new direct
OCI image/command profile. Commands may omit `targetId` only for deterministic
selection of `primary`, then a unique Web Target, then the sole declared Target;
any remaining ambiguity fails explicitly.

## Provider boundary

Each Provider must return typed receipts for:

- probe and dependency readiness;
- prepared immutable configuration digest;
- started presentation and process observations;
- readiness or typed failure;
- refreshed observations;
- logs scoped to the instance;
- capture provenance scoped to the instance;
- stop and removal cleanup.

Provider adapters never mutate Change, Attempt, Evidence or Candidate facts.
Capture remains an observation until the existing Human admission flow binds it
to exact Requirements and material basis.

## v1 construction boundary

This change establishes target-addressed identity, persistence, commands,
selection and the Provider/Presentation seams while implementing the Web
Containerization path. It does not pretend that unimplemented Tauri, Electron or mobile
drivers are ready. Catalog resolution must continue to report missing packages
or unsupported capabilities as an explicit boundary.

## Acceptance

- one Attempt stores two bindings without overwrite;
- each binding has a distinct runtime identity and provider resource name;
- refresh, logs, capture, activity, stop and remove address `targetId`;
- changing one target profile invalidates only that target qualification;
- retired Docker/Compose profiles and commands have no reachable compatibility path;
- Detail never selects a Runtime from incidental array order;
- Web Containerization start, readiness, capture and cleanup remain green;
- restart reconciliation settles every transitional instance independently.
