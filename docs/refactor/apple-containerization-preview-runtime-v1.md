# Apple Containerization Preview Runtime v1

## Decision

Web Preview is implemented directly with Apple's `Containerization` Swift
Package on Apple silicon and macOS 26. Sdable does not invoke, embed, discover,
or fall back to Docker or Compose. Retired profile schemas and commands are
incompatible by design.

## Ownership

The Core profile owns one direct OCI image, start command, container port,
worktree mount target, working directory, environment, routes, and readiness
timeout. One Attempt and Runtime Target deterministically produce one runtime
instance identity. The Preview Controller owns lifecycle state; the Swift
Runtime Host owns the VM, container process, loopback proxy, logs, and cleanup.
The WebView only projects these facts.

## Managed runtime

The signed Runtime Host is bundled with the application and carries only the
`com.apple.security.virtualization` entitlement. The pinned Linux kernel is a
managed download verified by SHA-256. The pinned `vminit` and project OCI image
are resolved by Containerization. Users do not install a separate container
desktop application.

The Runtime Host protocol is versioned JSON with five commands:

- `probe` reports Host, platform, protocol, and managed-kernel readiness;
- `prepare <runtime-root>` downloads and verifies required managed assets;
- `images <runtime-root>` lists images in the Host-owned OCI store;
- `pull-image <runtime-root> <reference>` pulls an image into that same store;
- `run <spec>` starts one Attempt-scoped instance and emits its loopback
  endpoint before remaining alive as the lifecycle owner.

## Lifecycle

Start validates the exact profile and worktree binding, prepares assets, writes
an Attempt-private run spec, starts the Host, persists its PID and endpoint, and
requires an HTTP success response before projecting Ready. Refresh observes the
Host PID. Logs are tailed from the Attempt-private log. Stop signals the Host,
waits for termination, and removes process authority. Remove also deletes the
Attempt runtime directory. Failed protocol, projection, or readiness steps
terminate and reap the Host before returning failure.

Each container receives a read-write share of only its exact managed worktree.
The public endpoint is dynamically allocated on `127.0.0.1`; project profiles
cannot choose a host port. Runtime state and downloaded assets never enter the
governed worktree.

## Preview and Evidence

The embedded Detail preview consumes only the persisted loopback endpoint.
Playwright capture remains a separate bundled driver. Capture output is a
temporary observation until the existing Evidence admission path binds it to
exact Requirements and material basis; runtime readiness never implies Ready,
Human Accept, or merge.

## Acceptance

- Host build and probe pass on Apple silicon macOS 26 with the entitlement;
- first preparation verifies the pinned kernel and subsequent probes report it;
- two Attempt instances receive distinct identities and loopback endpoints;
- each endpoint serves only its bound worktree and reflects edits;
- start, readiness failure, refresh, logs, stop, restart, and remove are tested;
- capture produces a valid non-empty PNG through the bundled browser;
- old Docker/Compose commands, schema variants, UI modes, tests, and active
  documentation have zero reachable residue.
