use super::*;
use rusqlite::OptionalExtension;
use serde::Deserialize;

#[allow(dead_code)]
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct V3Orchestration {
    project_id: ProjectId,
    revision: u64,
    paused: bool,
    pause_reason: String,
    work_limit: u32,
    blocked_limit: u32,
    authorization: Option<V3Delegation>,
}

#[allow(dead_code)]
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct V3Delegation {
    id: String,
    policy: String,
    granted_at_ms: u64,
}

pub(super) fn inspect_v3(db: &Connection, project: &ProjectId) -> Result<()> {
    validate_owner(db, project)?;
    if layout(db)? != registered_layouts()?[3] {
        return Err(ProjectStorageError::Unsupported(
            "Unregistered Project layout at data version 3".into(),
        ));
    }
    validate_configurations(db, project)?;
    if let Some(raw) = stored_configuration(db, project)? {
        let record: V3Orchestration = serde_json::from_str(&raw).map_err(failure)?;
        validate_project(&record.project_id, project)?;
    }
    Ok(())
}

pub(super) fn inspect_current(db: &Connection, project: &ProjectId) -> Result<()> {
    if let Some(raw) = stored_configuration(db, project)? {
        let record: crate::orchestration::ProjectOrchestration =
            serde_json::from_str(&raw).map_err(failure)?;
        validate_project(&record.project_id, project)?;
    }
    Ok(())
}

fn stored_configuration(db: &Connection, project: &ProjectId) -> Result<Option<String>> {
    let mut statement = db
        .prepare("SELECT project_id, record_json FROM orchestration_projects ORDER BY project_id <> ?1 DESC LIMIT 1")
        .map_err(failure)?;
    let record: Option<(String, String)> = statement
        .query_row([project.as_str()], |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()
        .map_err(failure)?;
    if let Some((owner, raw)) = record {
        if owner != project.as_str() {
            return Err(orchestration_owner_mismatch());
        }
        Ok(Some(raw))
    } else {
        Ok(None)
    }
}

fn validate_project(owner: &ProjectId, project: &ProjectId) -> Result<()> {
    if owner != project {
        return Err(orchestration_owner_mismatch());
    }
    Ok(())
}

fn orchestration_owner_mismatch() -> ProjectStorageError {
    ProjectStorageError::Invalid("Project orchestration owner does not match the database".into())
}

pub(super) fn remove_pause_fields(db: &Connection, project: &ProjectId) -> Result<()> {
    inspect_v3(db, project)?;
    db.execute(
        "UPDATE orchestration_projects
         SET record_json = json_remove(record_json, '$.paused', '$.pauseReason')
         WHERE project_id = ?1",
        [project.as_str()],
    )
    .map_err(failure)?;
    Ok(())
}
