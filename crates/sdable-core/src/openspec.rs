use crate::{OpenSpecManagedFile, OpenSpecOwnership};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Component, Path, PathBuf},
};

mod artifact_outputs;
mod catalog_files;
mod catalog_runtime;
mod change_materialization;
mod change_name;
mod change_operations;
mod context;
mod filesystem;
mod gateway;
mod governance;
mod projection;
mod runtime_manifest;
mod workflow_material;

pub use artifact_outputs::resolve_artifact_outputs;
pub use catalog_files::{
    CurrentSpecFile, CurrentSpecLocation, OpenSpecSpecDirectory, OpenSpecSpecEntry,
};
pub use catalog_runtime::*;
pub use change_materialization::{
    prepare_change_for_schema, prepare_pinned_change, verify_draft_pin,
};
pub use change_operations::*;
pub use context::{
    CONTEXT_GOVERNANCE_MODEL_NAME, CONTEXT_GOVERNANCE_MODEL_VERSION, ContextDiagnostic,
    ContextGovernanceMode, LocalContextMap, inspect_local_context_map,
    local_context_document_bytes, project_requires_context_governance, valid_context_id,
    verify_change_root,
};
pub use filesystem::uninstall_project;
pub use governance::{
    CHANGE_GOVERNANCE_FILE, GovernanceAssetIdentity, GovernanceModelIdentity, GovernanceResolution,
    OpenSpecSchema, PlanMaterialContract, ProjectGovernanceMode, ProjectGovernanceSelection,
    SDABLE_SCHEMA_NAME, SchemaArtifact, SchemaBinding, change_governance_binding_digest,
    change_model_from_bytes, formal_package_pin, governance_pin_yaml, governance_selection,
    is_external_schema, is_local_context_model, parse_project_schema,
    project_config_relative_paths, project_context_mode, project_default_schema, read_change_model,
    read_change_schema, require_available_workflow, resolve_project_schema, resolve_schema,
    select_committed_project_config, select_project_schema, valid_schema_name,
    verify_change_governance,
};
pub use projection::{OpenSpecRequirement, OpenSpecScenario};
pub use runtime_manifest::{
    OpenSpecBundleManifest, digest_runtime_tree, read_runtime_manifest, read_runtime_manifest_file,
    verify_runtime_files, verify_runtime_tree,
};
pub use workflow_material::inspect_external_submission;

#[cfg(test)]
use change_materialization::create_openspec_change_with_paths;
#[cfg(test)]
use change_operations::{
    OpenSpecValidationEnvelope, archive_openspec_change_with_paths,
    inspect_openspec_change_instructions_with_paths,
    inspect_openspec_change_requirements_with_paths, validate_openspec_change_with_paths,
};
#[cfg(test)]
use filesystem::init_project_with_paths;

#[cfg(test)]
#[path = "../../../quality/cases/rust/sdable-core/openspec/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../quality/cases/rust/sdable-core/openspec/governance_tests.rs"]
mod governance_tests;
