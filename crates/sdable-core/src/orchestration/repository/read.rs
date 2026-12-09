use super::projection::{decode, summary};
use super::*;
use rusqlite::{Connection, OptionalExtension};

pub struct OrchestrationReadRepository<'a> {
    db: &'a Connection,
}

impl AuthorityRepository {
    pub fn orchestration_read(&self) -> OrchestrationReadRepository<'_> {
        OrchestrationReadRepository { db: &self.db }
    }
}

impl OrchestrationReadRepository<'_> {
    pub fn next_prepared_candidate(
        &self,
        project: &ProjectId,
    ) -> Result<Option<PreparedDraftCandidate>, AuthorityError> {
        candidates::next_prepared_candidate(self.db, project)
    }

    pub fn adoption_candidates(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<AdoptionCandidate>, AuthorityError> {
        candidates::adoption_candidates(self.db, project)
    }

    pub fn observe_advance(
        &self,
        project: &ProjectId,
        kind: crate::orchestration::QueueObjectKind,
        id: &str,
    ) -> Result<crate::orchestration::AdvanceObservation, AuthorityError> {
        super::advance::observe_advance(self.db, project, kind, id)
    }

    pub fn orchestration_summary(
        &self,
        project: &ProjectId,
    ) -> Result<OrchestrationSummary, AuthorityError> {
        let tx = crate::project_storage::read_transaction(self.db).map_err(error)?;
        let value = summary(&tx, project)?;
        tx.commit().map_err(error)?;
        Ok(value)
    }

    pub fn project_queue(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<crate::orchestration::ProjectQueueObject>, AuthorityError> {
        let tx = crate::project_storage::read_transaction(self.db).map_err(error)?;
        let value = crate::orchestration::queue::read(&tx, project).map_err(error)?;
        tx.commit().map_err(error)?;
        Ok(value)
    }

    pub fn orchestration_snapshot(
        &self,
        project: &ProjectId,
    ) -> Result<OrchestrationSnapshot, AuthorityError> {
        let tx = crate::project_storage::read_transaction(self.db).map_err(error)?;
        let s = snapshot(&tx, project)?;
        tx.commit().map_err(error)?;
        Ok(s)
    }

    pub fn retained_terminal_subscriptions(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<OrchestrationSubscription>, AuthorityError> {
        let mut statement = self
            .db
            .prepare(
                "SELECT record_json FROM orchestration_subscriptions
             WHERE project_id=?1 AND active=0
               AND json_extract(record_json,'$.group')!='settled'
               AND json_extract(record_json,'$.settledReason') IS NOT NULL
             ORDER BY id",
            )
            .map_err(error)?;
        statement
            .query_map([project.as_str()], |row| row.get::<_, String>(0))
            .map_err(error)?
            .map(|row| decode(row.map_err(error)?))
            .collect()
    }

    pub fn orchestration_operation(
        &self,
        id: &str,
    ) -> Result<Option<OrchestrationOperation>, AuthorityError> {
        self.db
            .query_row(
                "SELECT record_json FROM orchestration_operations WHERE id=?",
                [id],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map_err(error)?
            .map(decode)
            .transpose()
    }

    pub fn prepared_markers(
        &self,
        changes: &[ChangeId],
    ) -> Result<Vec<PreparedCardMarker>, AuthorityError> {
        if changes.is_empty() {
            return Ok(Vec::new());
        }
        let marks = vec!["?"; changes.len()].join(",");
        let mut query = self.db.prepare(&format!(
            "SELECT change_id, marked, revision FROM change_prepared WHERE change_id IN ({marks})"
        )).map_err(error)?;
        let rows = query
            .query_map(
                rusqlite::params_from_iter(changes.iter().map(ChangeId::as_str)),
                |row| {
                    Ok(PreparedCardMarker {
                        change_id: ChangeId::from(row.get::<_, String>(0)?),
                        marked: row.get(1)?,
                        revision: row.get::<_, i64>(2)? as u64,
                    })
                },
            )
            .map_err(error)?;
        rows.collect::<Result<_, _>>().map_err(error)
    }

    pub fn merged_markers(
        &self,
        changes: &[ChangeId],
    ) -> Result<Vec<MergedMarker>, AuthorityError> {
        if changes.is_empty() {
            return Ok(Vec::new());
        }
        let marks = vec!["?"; changes.len()].join(",");
        let mut query = self
            .db
            .prepare(&format!(
                "SELECT change_id, command_id FROM change_accept_progress
             WHERE change_id IN ({marks}) AND done=1
               AND json_extract(presented_basis_json,'$.executionSource.kind')='delegated'"
            ))
            .map_err(error)?;
        let rows = query
            .query_map(
                rusqlite::params_from_iter(changes.iter().map(ChangeId::as_str)),
                |row| {
                    Ok(MergedMarker {
                        change_id: ChangeId::from(row.get::<_, String>(0)?),
                        command_id: row.get(1)?,
                    })
                },
            )
            .map_err(error)?;
        rows.collect::<Result<_, _>>().map_err(error)
    }
}
