use super::*;

/// Recognizes the frozen version-eight layout before terminal capture registrations exist.
pub(super) fn inspect_v8(db: &Connection, project: &ProjectId) -> Result<()> {
    validate_owner(db, project)?;
    super::super::schema::verify_v8(db)?;
    validate_configurations(db, project)?;
    orchestration::inspect_current(db, project)
}

/// Adds the execution-workspace owned terminal capture registrations.
pub(super) fn add_registrations(db: &Connection, project: &ProjectId) -> Result<()> {
    inspect_v8(db, project)?;
    db.execute_batch(super::TERMINAL_CAPTURE_LAYOUT)
        .map_err(failure)
}
