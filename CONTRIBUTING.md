# Contributing

Sdable 0.1.0 is a source preview. There is no signed installer or official
download yet; build and test from source.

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

See [0.1.0 source preview and build](docs/public/source-preview.md) for the
environment, inputs, commands and expected artifacts. Use the checks relevant to
your change; describe what you verified, including native or credentialed paths
you could not test.

Open a pull request against `main` and keep it up to date with the base branch.
The required checks cover dependency boundaries, database layout and migrations,
and reopening an upgraded project on macOS. Release candidates also need product
version and changelog verification. See the [merge checks and local commands](docs/development.md#合入主分支).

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
