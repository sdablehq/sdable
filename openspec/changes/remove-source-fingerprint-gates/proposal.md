# Simplify tests and runtime checks

## Why

The error-interface refactor changed mutable owner source bytes and therefore the registered Session 16→17 checksum, while the supported data and conversion contract stayed unchanged. Source freezes reject legitimate builds, migration continuation and restore. Managed JSON computes a second identity beside its atomic random revision. The test catalog also repeats whole suites and builds, while many purported behavior tests only match implementation text.

## What Changes

Remove migration source fingerprint generation and admission comparisons, immutable source lists, the write-expression inventory gate, and the hardcoded Tilt notice inventory digest. Preserve old receipts and audit fields verbatim; new records retain the serialized audit field with an empty value instead of calculating another source digest. Stable step identity, owner and source/target chain remain the migration contract. Do not rewrite the release compatibility lock or user data.

Use the existing random revision, writer lease and atomic publication for managed JSON CAS and uncertain-result recovery. Delete its redundant in-memory/file digest. Keep actual source/backup/target bytes at the separate maintenance publication boundary, downloaded artifact integrity, command idempotence and evidence/candidate applicability.

Delete source-spelling, private-structure, duplicate-count and static layout assertions that do not execute a Scenario. Consolidate repeated Core, Host and frontend-build execution in the existing Catalog; retain compile, type, build and necessary behavioral evidence. Remove obsolete bindings honestly instead of assigning broader Scenario names. No test platform, dependency scanner or replacement fingerprint mechanism is added.

## Impact

This modifies the existing proposal under the user's explicit priority on development and runtime efficiency. Low-frequency external edits that preserve a managed revision, unreviewed changes to a converter under the same step contract, new write call spellings and notice-inventory omissions are not defended by a second fingerprint system. Such limitations are accepted and recorded; validation still covers supported operations and common data-loss paths.

Current storage recovery requirements are copied in full before modification. Archived Changes remain unchanged. This is external, manual-governed development: Git commit, tests and source validation do not create a Run, Ready, Human Accept or release.
