# Scenario coverage

Status: Proposed; implementation independently reviewed, delivery acceptance pending.

| Capability | Requirement | Scenario | Verification |
| --- | --- | --- | --- |
| sdable-governance-package | Managed workflow profile has one isolated baseline | User global custom profile differs | Runtime smoke; isolated gateway test |
| sdable-governance-package | Managed workflow profile has one isolated baseline | Managed profile baseline is unavailable | Manifest validation; fail-closed test |
| sdable-governance-package | Versioned governance package has exact identity | Sdable governance schema validates | Managed CLI; staging validation |
| sdable-governance-package | Versioned governance package has exact identity | Governance model identity is malformed | Core resolver failure path |
| sdable-governance-package | Change fixes exact governance identity | Change created under managed governance | Governance Core test |
| sdable-governance-package | Change fixes exact governance identity | Governance pin creation fails | Missing-pin recovery and no-overwrite tests |
| sdable-governance-package | Change fixes exact governance identity | Same-name schema changes or shadows | Reserved-shadow and digest-mismatch tests |
| sdable-governance-package | Change fixes exact governance identity | User global schema has the selected name | Isolated runtime behavior |
| sdable-governance-package | Change fixes exact governance identity | Accepted schema links contribute to identity | Project schema link tests |
| sdable-governance-package | Change fixes exact governance identity | Project default upgraded | Upgrade/pin-retention test |
| sdable-governance-package | Change fixes exact governance identity | Pinned content is missing | Tamper and missing-pin tests |
| sdable-governance-package | Governance binding follows owned material | External schema source changes after Change creation | Project-source exact identity test |
| sdable-governance-package | Governance binding follows owned material | Legacy Change has no governance pin | Explicit legacy-binding and path validation tests |
| sdable-governance-package | Governance binding follows owned material | Agent-created native material has no pin | Unbound-material fail-closed test |
| project-management | Project OpenSpec governance is explicitly selected | New Project chooses Sdable governance | Core selection; UI/type compilation |
| project-management | Project OpenSpec governance is explicitly selected | New or existing Project keeps pure OpenSpec | Pure selection and upgrade test |
| project-management | Project OpenSpec governance is explicitly selected | Project chooses a project-local external schema | External schema Core test |
| project-management | Project OpenSpec governance is explicitly selected | Project changes its default for future Changes | Upgrade/pin-retention test |
| project-management | Project schema default uses one config writer | Update an existing meaningful Project config | `config.yml` preservation test |
| project-management | Native initialization is explicitly adopted | Native initialization bootstraps the Project | Required Host input; native init smoke |

No Current promotion or Wave 5 Context Map behavior is claimed by this Change.
