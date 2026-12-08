use std::path::{Path, PathBuf};

mod files;
mod local;
mod model;

use files::{contained_directory, optional_project_file};
pub use local::{LocalContextMap, inspect_local_context_map, local_context_document_bytes};
pub use model::ContextDiagnostic;

pub const CONTEXT_GOVERNANCE_MODEL_NAME: &str = "sdable-governance-model";
pub const CONTEXT_GOVERNANCE_MODEL_VERSION: u64 = 1;

pub(super) fn diagnostic(code: &str, message: impl Into<String>) -> ContextDiagnostic {
    ContextDiagnostic {
        code: code.into(),
        message: message.into(),
        path: None,
    }
}

pub(super) fn path_diagnostic(
    code: &str,
    message: impl Into<String>,
    path: impl Into<PathBuf>,
) -> ContextDiagnostic {
    ContextDiagnostic {
        code: code.into(),
        message: message.into(),
        path: Some(path.into()),
    }
}

pub fn project_requires_context_governance(project_root: &Path) -> Result<bool, ContextDiagnostic> {
    super::governance::project_context_mode(project_root)
        .map(|mode| mode != ContextGovernanceMode::Other)
        .map_err(|error| diagnostic("contextMapReadFailed", error.to_string()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContextGovernanceMode {
    Other,
    Local,
}

pub fn verify_change_root(
    project_root: &Path,
    change_root: &Path,
) -> Result<(), ContextDiagnostic> {
    contained_directory(project_root, change_root, "changeGovernanceUnsafePath").map(|_| ())
}

pub fn valid_context_id(value: &str) -> bool {
    !value.contains('/') && valid_spec_key(value)
}

fn valid_spec_key(value: &str) -> bool {
    !value.is_empty()
        && value.split('/').all(|segment| {
            !segment.is_empty()
                && segment
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
                && !segment.starts_with('-')
                && !segment.ends_with('-')
                && !segment.contains("--")
        })
}

#[cfg(test)]
mod tests;
