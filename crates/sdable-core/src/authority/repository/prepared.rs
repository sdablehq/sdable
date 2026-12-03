use super::*;
fn encode<T: serde::Serialize>(value: &T) -> Result<String, AuthorityError> {
    serde_json::to_string(value).map_err(error)
}
fn decode<T: serde::de::DeserializeOwned>(s: String) -> Result<T, AuthorityError> {
    serde_json::from_str(&s).map_err(error)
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
        if let Some((prior, result)) = tx
            .query_row(
                "SELECT payload,result_json FROM change_prepared_commands WHERE id=?",
                [operation_id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
            )
            .optional()
            .map_err(error)?
        {
            if prior != payload {
                return Err(error("Prepared command payload changed"));
            }
            return decode(result);
        }
        let current = crate::authority_storage::read::project_change(&tx, change.as_str())?
            .ok_or_else(|| AuthorityError::ChangeNotFound(change.clone()))?;
        let current: crate::authority::ChangeRecord =
            serde_json::from_value(current).map_err(error)?;
        if &current.project_id != project {
            return Err(AuthorityError::ProjectMismatch);
        }
        let old = tx
            .query_row(
                "SELECT marked,operation_id,revision FROM change_prepared WHERE change_id=?",
                [change.as_str()],
                |r| {
                    Ok((
                        r.get::<_, bool>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)? as u64,
                    ))
                },
            )
            .optional()
            .map_err(error)?;
        if let Some((value, id, revision)) = &old {
            if id == operation_id {
                if *value != marked {
                    return Err(error("Prepared command payload changed"));
                }
                return Ok(PreparedMarker {
                    change_id: change.clone(),
                    marked,
                    operation_id: id.clone(),
                    revision: *revision,
                });
            }
        }
        if current.stage != Stage::Draft {
            return Err(AuthorityError::InvalidTransition {
                from: current.stage,
                to: Stage::Draft,
            });
        }
        let revision = old.as_ref().map(|r| r.2).unwrap_or(0);
        if revision != expected_marker_revision {
            return Err(AuthorityError::StaleRevision {
                expected: expected_marker_revision,
                actual: revision,
            });
        }
        if old.as_ref().map(|r| r.0).unwrap_or(false) == marked {
            let prior = PreparedMarker {
                change_id: change.clone(),
                marked,
                operation_id: old.as_ref().map(|r| r.1.clone()).unwrap_or_default(),
                revision,
            };
            tx.execute(
                "INSERT INTO change_prepared_commands VALUES(?1,?2,?3,?4)",
                (operation_id, project.as_str(), payload, encode(&prior)?),
            )
            .map_err(error)?;
            tx.commit().map_err(error)?;
            return Ok(prior);
        }
        crate::project_storage::require_writable_change(&tx, project, change.as_str())
            .map_err(error)?;
        let next = PreparedMarker {
            change_id: change.clone(),
            marked,
            operation_id: operation_id.into(),
            revision: revision + 1,
        };
        tx.execute("INSERT INTO change_prepared VALUES(?1,?2,?3,?4) ON CONFLICT(change_id) DO UPDATE SET marked=excluded.marked,operation_id=excluded.operation_id,revision=excluded.revision",(change.as_str(),marked,operation_id,next.revision as i64)).map_err(error)?;
        tx.execute(
            "INSERT INTO change_prepared_commands VALUES(?1,?2,?3,?4)",
            (operation_id, project.as_str(), payload, encode(&next)?),
        )
        .map_err(error)?;
        tx.commit().map_err(error)?;
        Ok(next)
    }
}
