use super::{ErrorScope, ScopedError};
use crate::RegistryError;

impl From<RegistryError> for ScopedError {
    fn from(error: RegistryError) -> Self {
        let scope = ErrorScope::named(match error.root_failure() {
            RegistryError::ConsentRequired => "projectConsentRequired",
            RegistryError::SourceMissing(_) => "projectSourceMissing",
            RegistryError::SourceNotDirectory(_) => "projectSourceNotDirectory",
            RegistryError::DuplicateProject(_) => "projectDuplicate",
            RegistryError::ProjectNotFound(_) => "projectNotRegistered",
            RegistryError::ProjectControlConflict(_) => "projectControlConflict",
            RegistryError::ProjectControlBusy(_) => "projectControlBusy",
            RegistryError::ProjectControlInvalid(_) => "projectControlInvalid",
            RegistryError::ProjectIdentityMismatch { .. } => "projectIdentityMismatch",
            RegistryError::GitInitFailed(_) => "projectGitInitFailed",
            RegistryError::Persistence(_) => "projectRegistryPersistence",
            RegistryError::Caused { .. } => unreachable!("root failure has no cause wrapper"),
        });
        scope.source(error)
    }
}
