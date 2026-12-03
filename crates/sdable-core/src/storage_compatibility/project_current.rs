use crate::{
    ProjectId,
    configuration_storage::{self, ConfigurationIdentity},
    project_storage::ProjectStorageError,
};
use rusqlite::Connection;
use serde_json::Value;
pub(crate) fn identities(project: &ProjectId) -> [ConfigurationIdentity; 3] {
    [
        crate::runtime::RuntimeStore::storage_identity(project),
        crate::principle::PrincipleStore::storage_identity(project),
        crate::guide::GuideStore::storage_identity(project),
    ]
}
pub(crate) fn validate_value(
    identity: &ConfigurationIdentity,
    value: &Value,
    project: &ProjectId,
) -> Result<(), ProjectStorageError> {
    let round_trip = match identity.kind.as_str() {
        "project.runtime" => {
            let typed: crate::runtime::RuntimeStore = serde_json::from_value(value.clone())
                .map_err(ProjectStorageError::invalid_input)?;
            typed
                .validate_storage(project)
                .map_err(crate::error::ErrorInput::message)
                .map_err(ProjectStorageError::invalid_input)?;
            serde_json::to_value(typed).map_err(ProjectStorageError::invalid_input)?
        }
        "project.principles" => {
            let typed: crate::principle::PrincipleStore = serde_json::from_value(value.clone())
                .map_err(ProjectStorageError::invalid_input)?;
            typed
                .validate_current()
                .map_err(crate::error::ErrorInput::message)
                .map_err(ProjectStorageError::invalid_input)?;
            typed
                .validate_project_owner(project)
                .map_err(crate::error::ErrorInput::message)
                .map_err(ProjectStorageError::invalid_input)?;
            serde_json::to_value(typed).map_err(ProjectStorageError::invalid_input)?
        }
        "project.guides" => {
            let typed: crate::guide::GuideStore = serde_json::from_value(value.clone())
                .map_err(ProjectStorageError::invalid_input)?;
            typed
                .validate_storage(project)
                .map_err(crate::error::ErrorInput::message)
                .map_err(ProjectStorageError::invalid_input)?;
            serde_json::to_value(typed).map_err(ProjectStorageError::invalid_input)?
        }
        _ => {
            return Err(ProjectStorageError::invalid_input(
                "Unknown Project configuration kind",
            ));
        }
    };
    if round_trip != *value {
        return Err(ProjectStorageError::invalid_input(
            "Current Project configuration would normalize on write",
        ));
    }
    Ok(())
}
pub(crate) fn validate_configurations(
    db: &Connection,
    project: &ProjectId,
) -> Result<(), ProjectStorageError> {
    for identity in identities(project) {
        let snapshot = configuration_storage::read_value(db, &identity)
            .map_err(ProjectStorageError::invalid_input)?;
        validate_value(&identity, &snapshot.value, project)?;
    }
    Ok(())
}
