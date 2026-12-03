## Why

OpenSpec `2.1.1` keeps workflow profile in isolated global configuration, keeps
Project default schema as a name in `openspec/config.yaml` or `config.yml`, and
stores only a schema name in Change `.openspec.yaml`. A same-name project, user
or package schema can therefore change the meaning of an existing Change.
Sdable also has no versioned way to ship its own schema and governance model
while preserving pure OpenSpec and externally supplied schemas.

## What Changes

- Define one Sdable-managed runtime profile baseline: the managed environment
  isolates user-global profile state and applies the OpenSpec `core` workflow
  set. The same isolation prevents user-global schemas from satisfying managed
  material. Project and Change documents do not pin or own a profile.
- Add `sdable-schema-v1` as a versioned governance asset containing an
  OpenSpec schema and an optional Sdable governance model identity.
- Let a Project explicitly retain pure OpenSpec, choose the Sdable schema, or
  select a project-local external schema. Existing Projects are not migrated.
- Record the Project default schema through the OpenSpec-supported Project
  configuration path; do not create a second Project setting authority.
- When a Change is created, pin the exact resolved schema/model content
  identity in a Sdable-owned sidecar. The OpenSpec metadata remains the native
  schema name needed by the CLI.
- Preserve OpenSpec's `package`/`project` source in the pin and fail closed when
  a pinned identity is missing, resolves to different content, or is shadowed by
  a same-name project-local managed schema.
- Make schema/model upgrade explicit. New Changes use the new Project default;
  existing Changes retain their pin. Project material migration is excluded
  from this Wave and requires a separate explicit Change.
- Keep Agent-facing snapshots as execution material only; native Change material
  without a sidecar remains unbound rather than becoming implicit governance.

## Capabilities

### New Capabilities

- `sdable-governance-package`: managed profile baseline, versioned schema/model
  identity and immutable Change binding.

### Modified Capabilities

- `project-management`: explicit Project governance selection and explicit
  default-schema upgrade without forced migration.

## Impact

Affected code spans managed OpenSpec manifest/staging, Core governance asset
resolution and Change creation, Host Project OpenSpec initialization/config
commands, Change materialization, and Project setup presentation. Existing
Project `openspec/` semantics, Current Spec projection, runtime execution and
Node selection remain owned by their current boundaries. Context Map content,
Context landing and Wave 5-6 refactors are outside this Change.
