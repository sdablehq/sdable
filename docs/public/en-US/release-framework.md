---
type: Development Guide
title: Release candidates and installers
description: Review one candidate per product and verify the App installer before publication.
tags: [sdable, development, release, github]
status: stable
generated:
  by: codex/gpt-6
  at: "2026-12-24T03:23:50Z"
sources:
  - id: packages
    resource: "../../../release-please-config.json"
    title: Packages
  - id: candidate
    resource: "../../../tooling/build/src/release/candidate.ts"
    title: Candidate
  - id: cli
    resource: "../../../scripts/release-candidate.ts"
    title: Cli
  - id: workflow
    resource: "../../../.github/workflows/release-candidate.yml"
    title: Workflow
  - id: framework
    resource: "../../../tooling/build/src/release/framework.ts"
    title: Framework
  - id: draft
    resource: "../../../tooling/build/src/release/app-release.ts"
    title: Draft
  - id: draftWorkflow
    resource: "../../../.github/workflows/app-release-draft.yml"
    title: Draftworkflow
---

[简体中文](../release-framework.md) · [Documentation](index.md)

# Products and versions

Each product has a `package.json` with `sdableDelivery.id`, a `version.txt` and a `CHANGELOG.md`. The App uses `v<version>` under `apps/desktop/`. The independent catalog uses `connector-catalog-v<version>` under `connectors/catalog/`. Web and Tauri Preview releases remain deferred.[^packages][^candidate]

# Prepare and review

After a merge into main, the workflow uses Release Please to calculate versions and refresh a single PR per eligible product. The manual workflow can prepare a candidate for changes outside the product directory. It reuses an existing candidate. With no new commits it has nothing to prepare. An audited initial commit with the same recorded version can serve as the baseline for a product launched without its own tag.[^workflow][^cli]

Review the baseline, target commit, comparison, pending commits and manual edits. Add a `## Unreleased` section above previous versions in the product changelog. Write `### English` followed by `### 简体中文`, with `####` for subsections. The candidate replaces the temporary heading with its version. Otherwise edit the generated notes on the candidate branch. Refreshes preserve manual changes. Verify the meaning of both versions and any backup warnings by hand.

The candidate check compares version files, the manifest, changelog and mirrors. For the App these include Tauri configuration, the host Cargo manifest and the root Cargo lockfile. It checks translation order, presence, bullet counts, inline code and semantic version strings.[^framework]

```sh
pnpm release:check
pnpm release:candidate verify --product app
pnpm release:candidate verify --product connector-catalog
```

# Deliver a draft

Merging the App release PR starts a production build from the merge commit. The workflow checks notices, Developer ID signing, notarization, stapling and Gatekeeper. The final App from the verified DMG is archived and signed for in-app updates. The workflow retains the DMG, archive, signature, manifest and build record and checks the downloaded SHA-256 of each attachment. After publication, a separate workflow verifies the public downloads and signature before advancing the app-updates branch.[^draftWorkflow][^draft]

A retry can use the retained material, including from a specified earlier run. A published release, a different commit for the tag or conflicting installer bytes stop delivery. Check the installed application before publishing the draft. Local simulation cannot certify Apple signing, live agents or the public download.

[^packages]: [../release-please-config.json](../../../release-please-config.json)
[^candidate]: [release/candidate.ts](../../../tooling/build/src/release/candidate.ts)
[^cli]: [scripts/release-candidate.ts](../../../scripts/release-candidate.ts)
[^workflow]: [workflows/release-candidate.yml](../../../.github/workflows/release-candidate.yml)
[^framework]: [release/framework.ts](../../../tooling/build/src/release/framework.ts)
[^draft]: [release/app-release.ts](../../../tooling/build/src/release/app-release.ts)
[^draftWorkflow]: [workflows/app-release-draft.yml](../../../.github/workflows/app-release-draft.yml)
