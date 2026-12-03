## ADDED Requirements

### Requirement: Change execution admission is Change-scoped

Change Stop, Delete cleanup and Remove cleanup SHALL use an execution admission
fence scoped to the exact Project and Change. That fence SHALL reject overlapping
starts or stops for the same Change and SHALL NOT block execution starts for
other Changes in the same Project. Its start drain SHALL wait only for starts of
the same Change.

#### Scenario: One Change cleanup leaves another Change executable

- **WHEN** one Change has Delete or Remove cleanup admission active and another Change already has an in-flight execution start
- **THEN** another Change in the same Project SHALL remain eligible to start or continue under its own admission
- **AND** the cleaning Change's start drain SHALL NOT wait for the other Change's in-flight start
- **AND** the Project SHALL NOT enter a Project-wide stopping state solely because of that cleanup

#### Scenario: Same-Change admission conflict remains fenced

- **WHEN** the same Change requests an overlapping stop, cleanup or start admission
- **THEN** the shared execution admission owner SHALL reject the overlapping request
- **AND** the conflict SHALL retain the exact Project and Change identity

### Requirement: Project-wide operations retain broad execution admission

Project close, Project removal, storage maintenance and other operations that
explicitly own whole-Project quiescence SHALL retain Project-wide execution
admission.

#### Scenario: Project-wide close retains broad admission

- **WHEN** Project close, Project removal or Project maintenance owns whole-Project quiescence
- **THEN** the Project-wide execution fence SHALL reject unrelated Change starts as before
- **AND** Change-scoped admission SHALL NOT weaken that Project-wide operation
