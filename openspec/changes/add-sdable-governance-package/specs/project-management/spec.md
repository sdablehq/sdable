## ADDED Requirements

### Requirement: Project OpenSpec governance selection is explicit

A Project SHALL explicitly retain pure OpenSpec, select the Sdable governance
schema, or select a project-local external schema. The selected default SHALL be
stored only through the OpenSpec-supported Project configuration. Existing
Projects SHALL NOT be migrated or inferred into a different mode.

The mode SHALL be derived from the native schema name namespace and verified
source; Sdable SHALL NOT persist a second mode field.

#### Scenario: New Project chooses Sdable governance

- **WHEN** Human creates Project governance with the Sdable choice
- **THEN** the Project default schema SHALL be `sdable-schema-v1`
- **AND** Project initialization SHALL verify the managed schema before reporting success

#### Scenario: New or existing Project keeps pure OpenSpec

- **WHEN** Human chooses pure OpenSpec or an existing Project is opened without an explicit governance change
- **THEN** the Project default SHALL remain the OpenSpec `spec-driven` schema or its existing value
- **AND** a project-local schema named `spec-driven` SHALL fail closed rather than replace pure mode

#### Scenario: Project chooses a project-local external schema

- **WHEN** Human selects a named external schema
- **THEN** the schema SHALL resolve from `openspec/schemas/<name>` inside that Project
- **AND** names beginning `sdable-` and the reserved `spec-driven` name SHALL NOT be accepted as external selections
- **AND** a package-only or user-global same-name schema SHALL NOT satisfy the selection

#### Scenario: Project changes its default for future Changes

- **WHEN** Human explicitly upgrades the Project default schema
- **THEN** the OpenSpec Project configuration SHALL be updated through its owning command
- **AND** existing Changes SHALL remain unchanged until an explicit material migration is separately approved

### Requirement: Project schema default uses one config writer

One Sdable Project-config adapter SHALL own the final Project schema write. It
SHALL update the active supported `config.yaml`/`config.yml` file, preserve
existing configuration keys and values, validate the selected workflow and resulting YAML mapping, and publish
the Project config atomically.

#### Scenario: Update an existing meaningful Project config

- **WHEN** Human changes the default schema on a config that already contains context, rules or operation guidance
- **THEN** those existing values SHALL remain present and semantically unchanged, including fields OpenSpec ignores or warns about. An explicit switch SHALL succeed with native warnings reported by the schema validation already performed for the switch; silently ignored fields SHALL remain silent
- **AND** a validation or publish failure SHALL retain the original config

### Requirement: Native initialization is explicitly adopted

Native initialization SHALL remain the bootstrap producer. When another
selection is requested, initialization SHALL route its final selection through
the one Sdable Project-config adapter. Direct native or Agent config mutation
SHALL NOT be treated as an already verified Sdable selection.

#### Scenario: Native initialization bootstraps the Project

- **WHEN** Sdable initializes a Project with a selected governance schema
- **THEN** native initialization MAY create the initial Project config
- **AND** the selected schema, including pure `spec-driven`, SHALL be validated and written through the one Sdable Project-config adapter before success is reported
- **AND** a direct native `schema init --default` SHALL NOT be used as a managed Sdable selection
