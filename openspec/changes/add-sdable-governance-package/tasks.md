## 1. Contract

- [x] 1.1 Verify OpenSpec 2.1.1 profile, schema resolution, metadata and CLI behavior; define the Wave 4 product delta and implementation contract.
- [x] 1.2 Independently review the amended contract against C2 and current owners; resolve all frozen-contract findings before implementation.

## 2. Governance package

- [x] 2.1 Add the versioned `sdable-schema-v1` asset and governance-model identity; stage it in the managed OpenSpec package and include it in runtime/tree checks.
- [x] 2.2 Implement one Core governance resolver over the managed gateway: cwd-bound schema which/validate, exact source, reserved namespaces, canonical tree/model digest and unsupported/mismatch failures.
- [x] 2.3 Fix the managed profile to the isolated core baseline; verify user-global custom profile cannot affect execution or be modified.

## 3. Project and Change binding

- [x] 3.1 Add explicit Project selection for pure OpenSpec, Sdable schema and project-local external schema; use one Project-config writer, reserve `spec-driven`/`sdable-*`, and leave existing Projects unchanged.
- [x] 3.2 Create the Change-owned governance sidecar for every new managed Change, bind only source/version/digests while native metadata owns the name, and preserve it through materialization/archive/recovery.
- [x] 3.3 Quarantine incomplete pin creation under the owning Change/command receipt; never delete possibly user-authored Change material.
- [x] 3.4 Add explicit default-schema upgrade for future Changes without rewriting existing Change pins or migrating material implicitly.
- [x] 3.5 Add explicit legacy Change binding; reject default inference for missing native schema metadata.

## 4. Verification

- [x] 4.1 Verify pure, Sdable and external selection; global profile isolation; exact pin across same-name shadowing; missing/mismatched asset; upgrade affecting only new Changes.
- [x] 4.2 Run independent contract and implementation CR, OpenSpec strict validation, focused Core/Host/quality checks and source-size/diff checks; record untested native/UI scope.
