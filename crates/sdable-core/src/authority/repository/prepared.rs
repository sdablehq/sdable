use super::*;
fn encode<T: serde::Serialize>(value: &T) -> Result<String, AuthorityError> {
    serde_json::to_string(value).map_err(error)
}
fn decode<T: serde::de::DeserializeOwned>(s: String) -> Result<T, AuthorityError> {
    serde_json::from_str(&s).map_err(error)
}

fn marker(db: &Connection, change: &ChangeId) -> Result<PreparedMarker, AuthorityError> {
    db.query_row(
        "SELECT marked,operation_id,revision FROM change_prepared WHERE change_id=?",
        [change.as_str()],
        |row| {
            Ok(PreparedMarker {
                change_id: change.clone(),
                marked: row.get(0)?,
                operation_id: row.get(1)?,
                revision: row.get::<_, i64>(2)? as u64,
            })
        },
    )
    .optional()
    .map(|stored| {
        stored.unwrap_or_else(|| PreparedMarker {
            change_id: change.clone(),
            marked: false,
            operation_id: String::new(),
            revision: 0,
        })
    })
    .map_err(error)
}

fn prepared_receipt<T: serde::de::DeserializeOwned>(
    db: &Connection,
    operation: &str,
    payload: &str,
) -> Result<Option<T>, AuthorityError> {
    let stored = db
        .query_row(
            "SELECT payload,result_json FROM change_prepared_commands WHERE id=?",
            [operation],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
        )
        .optional()
        .map_err(error)?;
    stored
        .map(|(prior, result)| {
            if prior != payload {
                return Err(error("Prepared command payload changed"));
            }
            decode(result)
        })
        .transpose()
}

fn record_prepared_receipt(
    db: &Connection,
    project: &ProjectId,
    operation: &str,
    payload: &str,
    result: &impl serde::Serialize,
) -> Result<(), AuthorityError> {
    db.execute(
        "INSERT INTO change_prepared_commands VALUES(?1,?2,?3,?4)",
        (operation, project.as_str(), payload, encode(result)?),
    )
    .map_err(error)?;
    Ok(())
}

fn write_marker(
    db: &Connection,
    mut current: PreparedMarker,
    marked: bool,
    operation: &str,
) -> Result<PreparedMarker, AuthorityError> {
    current.marked = marked;
    current.operation_id = operation.to_owned();
    current.revision += 1;
    db.execute(
        "INSERT INTO change_prepared VALUES(?1,?2,?3,?4)
         ON CONFLICT(change_id) DO UPDATE SET
           marked=excluded.marked,operation_id=excluded.operation_id,revision=excluded.revision",
        (
            current.change_id.as_str(),
            marked,
            operation,
            current.revision as i64,
        ),
    )
    .map_err(error)?;
    Ok(current)
}

impl AuthorityRepository {
    pub fn set_change_prepared(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
        expected_marker_revision: u64,
        marked: bool,
        operation_id: &str,
    ) -> Result<PreparedMarker, AuthorityError> {
        if operation_id.trim().is_empty() {
            return Err(error("Prepared command identity is required"));
        }
        let tx = self
            .begin_project_write(project, crate::project_storage::BeginWritePolicy::ORDINARY)
            .map_err(error)?;
        let payload = encode(&(project, change, expected_marker_revision, marked))?;
        if let Some(result) = prepared_receipt(&tx, operation_id, &payload)? {
            return Ok(result);
        }
        let current = crate::authority_storage::read::project_change(&tx, change.as_str())?
            .ok_or_else(|| AuthorityError::ChangeNotFound(change.clone()))?;
        let current: crate::authority::ChangeRecord =
            serde_json::from_value(current).map_err(error)?;
        if &current.project_id != project {
            return Err(AuthorityError::ProjectMismatch);
        }
        let old = marker(&tx, change)?;
        if old.operation_id == operation_id {
            if old.marked != marked {
                return Err(error("Prepared command payload changed"));
            }
            return Ok(old);
        }
        if current.stage != Stage::Draft {
            return Err(AuthorityError::InvalidTransition {
                from: current.stage,
                to: Stage::Draft,
            });
        }
        if old.revision != expected_marker_revision {
            return Err(AuthorityError::StaleRevision {
                expected: expected_marker_revision,
                actual: old.revision,
            });
        }
        let next = if old.marked == marked {
            old
        } else {
            crate::authority_storage::require_writable_change(&tx, project, change.as_str())
                .map_err(error)?;
            let next = write_marker(&tx, old, marked, operation_id)?;
            crate::orchestration::queue::observe_change_readiness(&tx, project, change)
                .map_err(error)?;
            next
        };
        record_prepared_receipt(&tx, project, operation_id, &payload, &next)?;
        tx.commit().map_err(error)?;
        Ok(next)
    }

    pub fn set_initiative_prepared(
        &mut self,
        project: &ProjectId,
        initiative: &str,
        marked: bool,
        operation: &str,
    ) -> Result<Vec<PreparedMarker>, AuthorityError> {
        if operation.trim().is_empty() {
            return Err(error("Prepared command identity is required"));
        }
        let tx = self
            .begin_project_write(project, crate::project_storage::BeginWritePolicy::ORDINARY)
            .map_err(error)?;
        let payload = encode(&(project, initiative, marked))?;
        if let Some(result) = prepared_receipt(&tx, operation, &payload)? {
            return Ok(result);
        }
        let active = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM initiatives WHERE initiative_id=?1 AND status='Active')",
                [initiative],
                |row| row.get::<_, bool>(0),
            )
            .map_err(error)?;
        if !active {
            return Err(error(
                "An active initiative is required to set its preparation",
            ));
        }
        let members = crate::initiative_plan::readiness::members(&tx, initiative).map_err(error)?;
        let mut changed = Vec::new();
        for member in members
            .into_iter()
            .filter(|member| member.editable && member.marked != marked)
        {
            let old = marker(&tx, &member.change_id)?;
            changed.push(write_marker(&tx, old, marked, operation)?);
        }
        if !changed.is_empty() {
            crate::orchestration::queue::refresh_initiative(&tx, project, initiative)
                .map_err(error)?;
        }
        record_prepared_receipt(&tx, project, operation, &payload, &changed)?;
        tx.commit().map_err(error)?;
        Ok(changed)
    }
}
