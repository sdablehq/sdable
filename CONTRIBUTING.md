# Contributing

[简体中文](CONTRIBUTING.zh-CN.md) · [Install and update](docs/public/en-US/install.md) · [Public documentation](docs/public/en-US/index.md)

The [latest release](https://github.com/sdablehq/sdable/releases/latest) includes a signed, Apple-notarized DMG for Apple Silicon Macs. For development, build from source and use an isolated test project.

For work on the next version, start with the [product principles](docs/adr/ADR-0003-product-principles.md)
for exploration and delivery. Use the [engineering principles](docs/adr/ADR-0002-engineering-principles.md)
to guide reuse, package boundaries and the scope of refactoring. During design,
implementation and review, check whether a question is a familiar problem in
another form. Look at Sdable and comparable implementations, including their
failure cases and tests. Resolve routine choices within the agreed scope.
Bring back only the remaining product tradeoff or gap, with evidence and a
recommendation. Check the [dependency boundaries](docs/dependency-boundaries.md)
before adding a module or introducing a dependency.

For existing delivery workflows, see the [delivery and governance principles](docs/refactor/product-principles.md)
and the affected [Current Spec](openspec/specs/). Sdable maintains the engineering
Principles for this project. Proposed behavior belongs in an
OpenSpec Change before implementation. Keep implementation, scenarios and checks aligned.

## Build and test

Set up an Apple Silicon Mac using the [source build guide](README.md#build-from-source).
From the repository root run `pnpm setup`, `pnpm typecheck` and the tests relevant to your change.
Describe what you verified and any untested native or credentialed paths.
See the [test workbench](docs/public/en-US/testing-workbench.md).

Open a pull request against `main` and keep it up to date with the base branch.
The required checks cover dependency boundaries, database layout and migrations,
and reopening an upgraded project on macOS. Release candidates also need product
version and changelog verification. See the [merge checks and local commands](docs/development.md#合入主分支).

### Desktop changes

Add each shared Rust case to the [desktop catalog](quality/catalog/desktop-contracts.txt) by package and full test name, and run it in both native jobs. Both result lists must match the catalog exactly. Keep platform fixtures separate and test unsupported capabilities and recovery.

Keep product rules in shared code. Put operating system calls in the owning adapter and add a shared regression case for each feature or fix. Run `pnpm check:architecture` and `pnpm typecheck`. Compare both native jobs and the case lists in [Desktop contracts](.github/workflows/desktop-contracts.yml). Report the commit, OS, architecture, failing step, phase and numeric error code. Remove account names, local paths, tokens and project content from diagnostics. Document unavailable capabilities in the [acceptance checklist](openspec/changes/support-windows-macos/tasks.md).

## Public content

Update both English and Simplified Chinese pages and keep the language links reciprocal.
The App and Connector Catalog have independent releases. Use English Conventional
Commit subjects to describe user-visible changes. The release candidate generates
English notes by default and both languages in LLM mode. If you add Simplified Chinese to `CHANGELOG.md`, place it after English
and keep versions, code identifiers and upgrade warnings consistent.
See [release candidates and review](docs/public/en-US/release-framework.md).

## Code review

The [source size policy](quality/config/source-size-policy.ts) sets a default
limit of 1000 physical lines for behavior source files. When an edited file
reaches 900 physical lines, split it by responsibility or state ownership.
Keep the original and each extracted file within 800 nonblank lines. Review
the callers and failure paths across the split. Limit formatting to files
changed for the task and isolate any repository-wide formatting in its own commit.

Production code must avoid introducing assertions, including debug assertions,
type assertions and panics used to enforce assumptions. Express invariants in
types, constructors or storage constraints. Handle supported failures at the
responsible boundary using the [error contract](openspec/specs/diagnostics/occurrences/spec.md).

## Issues and reports

Use the public [GitHub Issues](https://github.com/sdablehq/sdable/issues) for
ordinary reproducible bugs and feature discussion. Do not include credentials,
personal project contents, session transcripts, private runtime data or
vulnerability details in a public Issue. See [SECURITY.md](SECURITY.md) for
sensitive reports.

Use a focused branch and commit. Human confirmation and acceptance cannot be
inferred from a PR, a test or an Agent response.
