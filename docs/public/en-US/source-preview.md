---
type: Development Guide
title: 0.1.0 source preview
description: Historical build instructions for the original source-only snapshot.
tags: [sdable, development, build, release]
status: stable
generated:
  by: codex/gpt-6
  at: "2026-12-24T03:23:50Z"
sources:
  - id: package
    resource: "../../../package.json"
    title: Package
  - id: setup
    resource: "../../../tooling/build/src/application-build-context.ts"
    title: Setup
  - id: packaging
    resource: "../../../apps/desktop/scripts/package-tauri.ts"
    title: Packaging
  - id: bundle-check
    resource: "../../../tooling/build/src/check-tauri-bundle.ts"
    title: Bundle check
  - id: workflow
    resource: "../../../.github/workflows/production-build.yml"
    title: Workflow
  - id: distribution
    resource: "../../../openspec/specs/release-verification/distribution/spec.md"
    title: Distribution
  - id: macos
    resource: "../../release/macos.md"
    title: Macos
---

[简体中文](../source-preview.md) · [Documentation](index.md)

# Historical scope

These instructions describe [v0.1.0](https://github.com/sdablehq/sdable/tree/v0.1.0). For current downloads see [Install and update](install.md). The preview did not distribute a signed installer, standalone Web or Tauri Preview bundles, or a public Preview catalog.[^distribution][^macos]

# Prepare a checkout

Use an Apple Silicon Mac, Xcode Command Line Tools, stable Rust with edition 2024 support, Node.js 24+ and pnpm 11.5.0. The build uses `pnpm-lock.yaml`, `Cargo.lock` and application configuration under `config/`. Setup fetches Apple Silicon dependencies and prepares OpenSpec resources, sidecars and notices. Node is installed separately.[^package][^setup]

```sh
pnpm setup
pnpm typecheck
pnpm build
pnpm check -- --list
pnpm check
pnpm check:release
pnpm test:fast
pnpm test:full
```

The first check runs the fast plan. Release checks include Core, runtime, production build and browser scenarios. The test commands select editable sets. Live agents, native acceptance and signing have separate prerequisites.

# Build artifacts

Use `pnpm package:app` for `target/release/bundle/macos/Sdable.app` and `pnpm package:dmg` with macOS `hdiutil` for `target/release/bundle/dmg/Sdable_0.1.0_*.dmg`. The historical production workflow requires private signing and notarization inputs. Never commit them.[^packaging][^workflow]

The bundle check validates executable and resource boundaries, including the exclusion of Node and Preview runtimes. Intermediate files under `apps/desktop/.runtime/` and `target/release/` are development materials. Distribution and real agent testing need their own evidence.[^bundle-check]

[^package]: [../package.json](../../../package.json)
[^setup]: [src/application-build-context.ts](../../../tooling/build/src/application-build-context.ts)
[^packaging]: [scripts/package-tauri.ts](../../../apps/desktop/scripts/package-tauri.ts)
[^bundle-check]: [src/check-tauri-bundle.ts](../../../tooling/build/src/check-tauri-bundle.ts)
[^workflow]: [workflows/production-build.yml](../../../.github/workflows/production-build.yml)
[^distribution]: [distribution/spec.md](../../../openspec/specs/release-verification/distribution/spec.md)
[^macos]: [release/macos.md](../../release/macos.md)
