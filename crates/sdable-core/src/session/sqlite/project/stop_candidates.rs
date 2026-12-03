use super::*;

impl SessionStore {
    pub fn project_stop_candidate_ids(
        path: &Path,
        project: &ProjectId,
    ) -> Result<Vec<SessionId>, SessionError> {
        let db = open_project(path, project, false)?;
        Self::project_stop_candidate_ids_in(&db)
    }

    pub fn project_stop_candidate_ids_owned(
        path: &Path,
        project: &ProjectId,
    ) -> Result<Vec<SessionId>, crate::error::ErrorInput> {
        crate::authority_storage::read_owned(
            path,
            project,
            crate::authority_storage::READ_DEADLINE,
            |repository| {
                Self::project_stop_candidate_ids_in(&repository.db)
                    .map_err(crate::error::ErrorInput::source)
            },
        )
    }

    fn project_stop_candidate_ids_in(db: &Connection) -> Result<Vec<SessionId>, SessionError> {
        let mut query = db.prepare(
            "SELECT id FROM sessions WHERE id IN (
                SELECT session_id FROM turns WHERE status IN ('\"starting\"','\"running\"','\"cancelling\"')
                UNION SELECT session_id FROM pending_delegated_followups
                UNION SELECT q.session_id FROM session_message_queues q, json_each(q.queue_json, '$.messages') m
                    WHERE json_extract(m.value, '$.state') IN ('pending','dispatching','steering','uncertain')
                UNION SELECT s.id FROM sessions s WHERE s.parent_session_id IS NOT NULL AND s.last_error IS NULL
                    AND s.status != '\"archived\"' AND NOT EXISTS (SELECT 1 FROM turns t WHERE t.session_id=s.id)
            ) ORDER BY id"
        ).map_err(persistence)?;
        let ids = query
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(persistence)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(persistence)?;
        Ok(ids.into_iter().map(SessionId::from).collect())
    }
}
